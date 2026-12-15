use std::io::{self, Write};

use crossterm::{
    cursor, queue,
    style::{Attribute, Color, ResetColor, SetAttribute, SetForegroundColor},
    terminal::{self, ClearType},
};

use crate::config::{Entry, EntryKind, Section};

const SIDE_GAP: u16 = 2;
const STACK_GAP: u16 = 1;
const MIN_BOX_WIDTH: u16 = 16; // wide enough to carry the "Directories" title inline
const BOX_CHROME: u16 = 6; // borders, side spaces, and the selection marker
const HINTS: &str = "hjkl move · Tab switch · Enter select · Esc quit";

/// Borders of the focused and idle boxes. Entries never reuse these colors, so
/// a selection never blends into the border it sits in.
const FOCUS_BORDER: Color = Color::Cyan;
const IDLE_BORDER: Color = Color::DarkGrey;

/// Where the highlight sits: an index into the picker's sections, and a row
/// inside that section.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cursor {
    pub section: usize,
    pub row: usize,
}

impl Cursor {
    /// The entry under the cursor.
    pub fn entry<'e>(self, sections: &[Section<'e>]) -> Option<&'e Entry> {
        sections.get(self.section)?.entries.get(self.row).copied()
    }
}

/// The position and size of one bordered box holding a section's entries.
struct Pane {
    index: usize,
    x: u16,
    y: u16,
    width: u16,
    height: u16,
}

/// The centered block: the boxes plus the preview and hint lines below them.
struct Layout<'a> {
    sections: &'a [Section<'a>],
    panes: Vec<Pane>,
    preview_y: u16,
    hint_y: u16,
}

impl<'a> Layout<'a> {
    fn new(sections: &'a [Section<'a>], width: u16, height: u16) -> Self {
        if sections.is_empty() {
            return Self {
                sections,
                panes: Vec::new(),
                preview_y: height / 2,
                hint_y: height / 2 + 1,
            };
        }

        let (widths, stacked) = box_widths(sections, width);
        let heights: Vec<u16> = sections.iter().map(box_height).collect();
        let content_height = if stacked {
            heights[0]
                .saturating_add(STACK_GAP)
                .saturating_add(heights[1])
        } else {
            heights.iter().copied().max().unwrap_or_default()
        };
        let top = height.saturating_sub(content_height.saturating_add(2)) / 2;

        let mut panes = Vec::with_capacity(sections.len());
        if stacked || sections.len() == 1 {
            let mut y = top;
            for index in 0..sections.len() {
                panes.push(Pane {
                    index,
                    x: width.saturating_sub(widths[index]) / 2,
                    y,
                    width: widths[index],
                    height: heights[index],
                });
                y = y.saturating_add(heights[index]).saturating_add(STACK_GAP);
            }
        } else {
            let total = widths[0].saturating_add(SIDE_GAP).saturating_add(widths[1]);
            let mut x = width.saturating_sub(total) / 2;
            for index in 0..sections.len() {
                panes.push(Pane {
                    index,
                    x,
                    y: top,
                    width: widths[index],
                    height: heights[index],
                });
                x = x.saturating_add(widths[index]).saturating_add(SIDE_GAP);
            }
        }

        let preview_y = top.saturating_add(content_height);
        Self {
            sections,
            panes,
            preview_y,
            hint_y: preview_y.saturating_add(1),
        }
    }
}

/// Pane widths, and whether the boxes have to stack instead of sitting side by
/// side. Two boxes are clamped to half the terminal before they stack, so they
/// stay side by side as long as each still has room for a readable label.
fn box_widths(sections: &[Section<'_>], width: u16) -> (Vec<u16>, bool) {
    let desired: Vec<u16> = sections.iter().map(desired_width).collect();
    if sections.len() < 2 {
        return (vec![desired[0].min(width)], false);
    }

    let natural = desired[0]
        .saturating_add(SIDE_GAP)
        .saturating_add(desired[1]);
    if natural <= width {
        return (desired, false);
    }

    let half = width.saturating_sub(SIDE_GAP) / 2;
    if half >= MIN_BOX_WIDTH {
        (vec![desired[0].min(half), desired[1].min(half)], false)
    } else {
        let clamped = width.saturating_sub(2);
        (vec![desired[0].min(clamped), desired[1].min(clamped)], true)
    }
}

fn desired_width(section: &Section<'_>) -> u16 {
    let label = section
        .entries
        .iter()
        .map(|entry| entry.label.chars().count())
        .max()
        .unwrap_or_default();
    u16::try_from(label)
        .unwrap_or(u16::MAX - BOX_CHROME)
        .saturating_add(BOX_CHROME)
        .max(MIN_BOX_WIDTH)
}

/// A box is its entries plus a top and a bottom border.
fn box_height(section: &Section<'_>) -> u16 {
    u16::try_from(section.entries.len())
        .unwrap_or(u16::MAX - 2)
        .saturating_add(2)
}

fn label_width(box_width: u16) -> usize {
    usize::from(box_width.saturating_sub(BOX_CHROME))
}

/// Draws the picker for the given configuration and cursor position.
pub fn draw(out: &mut impl Write, sections: &[Section<'_>], cursor: Cursor) -> io::Result<()> {
    draw_in(out, sections, cursor, screen_size())
}

/// Draws the picker inside a `width` x `height` area.
fn draw_in(
    out: &mut impl Write,
    sections: &[Section<'_>],
    cursor: Cursor,
    (width, height): (u16, u16),
) -> io::Result<()> {
    let (width, height) = (width.max(1), height.max(1));
    let layout = Layout::new(sections, width, height);

    let mut screen = Screen { out, width, height };
    screen.clear()?;

    for pane in &layout.panes {
        draw_pane(&mut screen, &layout.sections[pane.index], pane, cursor)?;
    }

    if let Some(entry) = cursor.entry(layout.sections) {
        screen.centered(
            layout.preview_y,
            &entry.kind.target(),
            color_of(entry),
            true,
        )?;
    }
    screen.centered(layout.hint_y, HINTS, Color::DarkGrey, false)?;

    screen.flush()
}

/// The terminal size, falling back to 80x24 when it cannot be queried or the
/// terminal reports an empty screen.
fn screen_size() -> (u16, u16) {
    match terminal::size() {
        Ok((width, height)) if width > 0 && height > 0 => (width, height),
        _ => (80, 24),
    }
}

/// The terminal surface, clipped to the screen.
struct Screen<'a, W: Write> {
    out: &'a mut W,
    width: u16,
    height: u16,
}

impl<W: Write> Screen<'_, W> {
    fn clear(&mut self) -> io::Result<()> {
        queue!(
            self.out,
            terminal::Clear(ClearType::All),
            cursor::MoveTo(0, 0)
        )
    }

    /// Writes `text` at `(x, y)`, skipping rows that fall off the screen.
    fn text(&mut self, x: u16, y: u16, text: &str, color: Color, bold: bool) -> io::Result<()> {
        if y >= self.height {
            return Ok(());
        }

        queue!(self.out, cursor::MoveTo(x, y), SetForegroundColor(color))?;
        if bold {
            queue!(self.out, SetAttribute(Attribute::Bold))?;
        }
        write!(self.out, "{text}")?;
        if bold {
            queue!(self.out, SetAttribute(Attribute::Reset))?;
        }
        queue!(self.out, ResetColor)
    }

    /// Writes `text` centered on row `y`, cut to the terminal width.
    fn centered(&mut self, y: u16, text: &str, color: Color, bold: bool) -> io::Result<()> {
        let text = truncate(text, usize::from(self.width));
        let x = self.width.saturating_sub(width_of(text)) / 2;
        self.text(x, y, text, color, bold)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

fn draw_pane<W: Write>(
    screen: &mut Screen<'_, W>,
    section: &Section<'_>,
    pane: &Pane,
    cursor: Cursor,
) -> io::Result<()> {
    let focused = cursor.section == pane.index;
    let border = if focused { FOCUS_BORDER } else { IDLE_BORDER };

    screen.text(
        pane.x,
        pane.y,
        &top_border(section, pane.width),
        border,
        focused,
    )?;

    for (row, entry) in section.entries.iter().enumerate() {
        let y = pane
            .y
            .saturating_add(1)
            .saturating_add(u16::try_from(row).unwrap_or(u16::MAX));
        draw_row(screen, pane, entry, focused && cursor.row == row, border, y)?;
    }

    let bottom = pane.y.saturating_add(pane.height).saturating_sub(1);
    screen.text(pane.x, bottom, &bottom_border(pane.width), border, focused)
}

fn draw_row<W: Write>(
    screen: &mut Screen<'_, W>,
    pane: &Pane,
    entry: &Entry,
    marked: bool,
    border: Color,
    y: u16,
) -> io::Result<()> {
    let width = label_width(pane.width);
    let label = truncate(&entry.label, width);
    let marker = if marked { "> " } else { "  " };
    let inner = format!(" {marker}{label:<width$} ");

    screen.text(pane.x, y, "│", border, false)?;
    let color = if marked { color_of(entry) } else { border };
    screen.text(pane.x.saturating_add(1), y, &inner, color, marked)?;
    screen.text(
        pane.x.saturating_add(pane.width).saturating_sub(1),
        y,
        "│",
        border,
        false,
    )
}

fn top_border(section: &Section<'_>, width: u16) -> String {
    let inner = usize::from(width.saturating_sub(2));
    let title = section.title;
    let title_len = title.chars().count();

    let mut top = String::from("┌");
    if title_len + 3 <= inner {
        top.push_str(&format!("─ {title} "));
        top.push_str(&"─".repeat(inner - title_len - 3));
    } else {
        top.push_str(&"─".repeat(inner));
    }
    top.push('┐');
    top
}

fn bottom_border(width: u16) -> String {
    let inner = usize::from(width.saturating_sub(2));
    format!("└{}┘", "─".repeat(inner))
}

fn color_of(entry: &Entry) -> Color {
    match &entry.kind {
        EntryKind::Directory(_) => Color::DarkGreen,
        EntryKind::Command(_) => Color::Yellow,
    }
}

fn width_of(text: &str) -> u16 {
    u16::try_from(text.chars().count()).unwrap_or(u16::MAX)
}

/// Cuts `text` down to at most `max` characters.
fn truncate(text: &str, max: usize) -> &str {
    text.char_indices()
        .nth(max)
        .map_or(text, |(index, _)| &text[..index])
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::config::{Config, Entry};

    fn dir(label: &str) -> Entry {
        Entry::directory(label, Path::new(label))
    }

    fn cmd(label: &str, command: &str) -> Entry {
        Entry::command(label, command)
    }

    fn config(entries: Vec<Entry>) -> Config {
        Config { entries }
    }

    fn rendered(sections: &[Section<'_>], cursor: Cursor) -> String {
        let mut out = Vec::new();
        draw_in(&mut out, sections, cursor, (80, 24)).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn boxes_side_by_side_when_wide_enough() {
        let config = config(vec![dir("Home"), cmd("S", "s")]);
        let sections = config.sections();
        let plan = Layout::new(&sections, 80, 24);

        assert_eq!(plan.panes.len(), 2);
        assert_eq!(plan.panes[0].y, plan.panes[1].y, "both boxes on one row");
        assert!(plan.panes[1].x >= plan.panes[0].x + plan.panes[0].width + SIDE_GAP);

        let left = plan.panes[0].x;
        let right = 80 - (plan.panes[1].x + plan.panes[1].width);
        assert!(
            left.abs_diff(right) <= 1,
            "the pair is centered horizontally, got {left} vs {right}"
        );
    }

    #[test]
    fn boxes_stay_side_by_side_when_clamped() {
        let config = config(vec![dir("AVeryLongDirectoryName"), cmd("S", "s")]);
        let sections = config.sections();
        let plan = Layout::new(&sections, 40, 24);

        assert_eq!(plan.panes.len(), 2);
        assert_eq!(plan.panes[0].y, plan.panes[1].y, "clamped, not stacked");
        assert!(plan.panes[0].width <= (40 - SIDE_GAP) / 2);
        assert_eq!(
            label_width(plan.panes[0].width),
            usize::from(plan.panes[0].width) - usize::from(BOX_CHROME),
            "the label field fills the box minus borders, spaces, and the marker"
        );
    }

    #[test]
    fn boxes_stack_when_too_narrow_to_clamp() {
        let config = config(vec![dir("Home"), cmd("S", "s")]);
        let sections = config.sections();
        let plan = Layout::new(&sections, 20, 24);

        assert_eq!(plan.panes.len(), 2);
        assert!(
            plan.panes[1].y >= plan.panes[0].y + plan.panes[0].height + STACK_GAP,
            "the second box sits below the first"
        );
        assert!(plan.panes.iter().all(|pane| pane.width <= 20));
    }

    #[test]
    fn a_single_group_gets_one_centered_box() {
        let config = config(vec![dir("Home"), dir("Repos")]);
        let sections = config.sections();
        let plan = Layout::new(&sections, 80, 24);

        assert_eq!(plan.panes.len(), 1);
        let pane = &plan.panes[0];
        assert_eq!(pane.x, (80 - pane.width) / 2);
        assert_eq!(pane.height, sections[pane.index].entries.len() as u16 + 2);
    }

    #[test]
    fn preview_and_hints_sit_under_the_boxes() {
        let config = config(vec![dir("Home"), cmd("S", "s")]);
        let sections = config.sections();
        let plan = Layout::new(&sections, 80, 24);
        let bottom = plan
            .panes
            .iter()
            .map(|pane| pane.y + pane.height)
            .max()
            .expect("two boxes");

        assert_eq!(plan.preview_y, bottom);
        assert_eq!(plan.hint_y, bottom + 1);
    }

    #[test]
    fn draws_bordered_boxes_with_titles() {
        let config = config(vec![dir("Home"), cmd("SSH", "ssh host")]);
        let text = rendered(&config.sections(), Cursor::default());

        assert!(text.contains('┌'), "boxes are drawn with borders");
        assert!(text.contains("Directories"));
        assert!(text.contains("Commands"));
    }

    #[test]
    fn selected_entries_never_blend_into_the_focused_border() {
        let directory = dir("Home");
        let command = cmd("SSH", "ssh host");

        assert_ne!(color_of(&directory), FOCUS_BORDER, "a directory keeps its own accent");
        assert_ne!(color_of(&command), FOCUS_BORDER, "a command keeps its own accent");
        assert_ne!(color_of(&directory), color_of(&command), "the two kinds differ");
    }

    #[test]
    fn marks_the_selected_entry() {
        let config = config(vec![dir("Home"), dir("Repos")]);
        let text = rendered(&config.sections(), Cursor { section: 0, row: 1 });

        assert!(text.contains("  Home"));
        assert!(text.contains("> Repos"));
    }

    #[test]
    fn preview_shows_the_bare_target_without_a_prefix() {
        let config = config(vec![dir("Home"), cmd("SSH", "ssh host -t zsh")]);

        let text = rendered(&config.sections(), Cursor::default());
        assert!(text.contains("Home"), "the directory path is shown");
        assert!(
            !text.contains("dir "),
            "no kind prefix clutters the preview"
        );

        let text = rendered(&config.sections(), Cursor { section: 1, row: 0 });
        assert!(text.contains("ssh host -t zsh"), "the command is shown");
    }

    #[test]
    fn shows_minimal_key_hints() {
        let config = config(vec![dir("Home")]);
        let text = rendered(&config.sections(), Cursor::default());

        for hint in ["hjkl", "Tab", "Enter", "Esc"] {
            assert!(text.contains(hint), "the hint line mentions {hint}");
        }
    }

    #[test]
    fn truncates_long_labels_into_the_clamped_box() {
        let long = |prefix: &str| format!("{prefix}DirectoryNameIndeedMoreWordsHereExtra");
        let config = config(vec![
            dir(&long("AVeryLong")),
            cmd("CShortButLongEnoughToClampThingHere", "s"),
        ]);
        let text = rendered(&config.sections(), Cursor { section: 1, row: 0 });

        assert!(
            text.contains("AVeryLongDirectoryNameIndeedMoreW"),
            "the label is cut to the clamped box width"
        );
        assert!(
            !text.contains("MoreWords"),
            "the tail never reaches the screen, not even the preview"
        );
    }

    #[test]
    fn truncate_cuts_text_to_the_given_width() {
        assert_eq!(truncate("AVeryLongDirectoryName", 9), "AVeryLong");
        assert_eq!(truncate("Home", 10), "Home");
        assert_eq!(truncate("abcdef", 3), "abc");
    }
}
