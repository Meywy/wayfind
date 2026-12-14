use std::fmt::Write as _;
use std::io::{self, Write};

use crossterm::{
    cursor, queue,
    style::{Attribute, Color, ResetColor, SetAttribute, SetForegroundColor},
    terminal::{self, ClearType},
};

use crate::config::{Config, Entry};

const COLUMN_GAP: u16 = 6;
const ROW_STEP: u16 = 2;
const MIN_LABEL_WIDTH: usize = 10;

struct Layout {
    columns: usize,
    rows_u16: u16,
    label_width: usize,
    cell_width: u16,
    start_x: u16,
    start_y: u16,
}

impl Layout {
    fn new(config: &Config, term_width: u16, term_height: u16) -> Self {
        debug_assert!(config.columns > 0);
        let columns = config.columns;
        let rows = config.entries.len().div_ceil(columns);
        let label_width = config
            .entries
            .iter()
            .map(|entry| entry.label.chars().count())
            .max()
            .unwrap_or(MIN_LABEL_WIDTH)
            .max(MIN_LABEL_WIDTH);
        let cell_width = label_width.saturating_add(2);
        let columns_u16 = u16::try_from(columns).unwrap_or(u16::MAX);
        let cell_width_u16 = u16::try_from(cell_width).unwrap_or(u16::MAX);
        let rows_u16 = u16::try_from(rows).unwrap_or(u16::MAX);
        let grid_width = columns_u16
            .saturating_mul(cell_width_u16)
            .saturating_add(columns_u16.saturating_sub(1).saturating_mul(COLUMN_GAP));
        let block_height = rows_u16.saturating_mul(ROW_STEP).saturating_add(2);

        Self {
            columns,
            rows_u16,
            label_width,
            cell_width: cell_width_u16,
            start_x: term_width.saturating_sub(grid_width) / 2,
            start_y: term_height.saturating_sub(block_height) / 2,
        }
    }

    fn position(&self, index: usize) -> (u16, u16) {
        let row = u16::try_from(index / self.columns).unwrap_or(u16::MAX);
        let column = u16::try_from(index % self.columns).unwrap_or(u16::MAX);
        let x = self
            .start_x
            .saturating_add(column.saturating_mul(self.cell_width.saturating_add(COLUMN_GAP)));
        let y = self.start_y.saturating_add(row.saturating_mul(ROW_STEP));
        (x, y)
    }
}

/// Draws the picker, reusing its scratch buffer between frames.
#[derive(Debug, Default)]
pub struct Renderer {
    status: String,
}

impl Renderer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn render(
        &mut self,
        out: &mut impl Write,
        config: &Config,
        selected: usize,
    ) -> io::Result<()> {
        let (term_width, term_height) = match terminal::size() {
            Ok((width, height)) if width > 0 && height > 0 => (width, height),
            _ => (80, 24),
        };
        let layout = Layout::new(config, term_width, term_height);

        queue!(out, terminal::Clear(ClearType::All), cursor::MoveTo(0, 0))?;

        for (index, entry) in config.entries.iter().enumerate() {
            draw_entry(out, &layout, entry, index, index == selected)?;
        }

        if let Some(entry) = config.entries.get(selected) {
            self.draw_status(out, &layout, entry, term_width)?;
        }

        out.flush()
    }

    fn draw_status(
        &mut self,
        out: &mut impl Write,
        layout: &Layout,
        entry: &Entry,
        term_width: u16,
    ) -> io::Result<()> {
        self.status.clear();
        let _ = write!(
            self.status,
            "{}  [hjkl / arrows, Enter, q]",
            entry.path.display()
        );
        truncate_to_chars(&mut self.status, usize::from(term_width));

        let status_width = u16::try_from(self.status.chars().count()).unwrap_or(u16::MAX);
        let status_x = term_width.saturating_sub(status_width) / 2;
        let status_y = layout
            .start_y
            .saturating_add(layout.rows_u16.saturating_mul(ROW_STEP));

        queue!(
            out,
            cursor::MoveTo(status_x, status_y),
            SetForegroundColor(Color::DarkGrey)
        )?;
        write!(out, "{}", self.status)?;
        queue!(out, ResetColor)
    }
}

fn draw_entry(
    out: &mut impl Write,
    layout: &Layout,
    entry: &Entry,
    index: usize,
    selected: bool,
) -> io::Result<()> {
    let (x, y) = layout.position(index);
    queue!(out, cursor::MoveTo(x, y))?;

    if selected {
        queue!(
            out,
            SetForegroundColor(Color::Cyan),
            SetAttribute(Attribute::Bold)
        )?;
        write!(out, "> ")?;
    } else {
        write!(out, "  ")?;
    }

    write!(out, "{:<width$}", entry.label, width = layout.label_width)?;

    if selected {
        queue!(out, SetAttribute(Attribute::Reset), ResetColor)?;
    }

    Ok(())
}

/// Cuts `text` down to at most `max` characters, in place.
fn truncate_to_chars(text: &mut String, max: usize) {
    if let Some((index, _)) = text.char_indices().nth(max) {
        text.truncate(index);
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn config(labels: &[&str]) -> Config {
        Config {
            columns: 2,
            entries: labels
                .iter()
                .map(|label| Entry {
                    label: (*label).to_string(),
                    path: PathBuf::from(*label),
                    key: None,
                })
                .collect(),
        }
    }

    #[test]
    fn positions_entries_row_major() {
        let layout = Layout::new(&config(&["a", "b", "c", "d"]), 80, 24);
        let (first_x, first_y) = layout.position(0);

        assert_eq!(
            layout.position(1),
            (first_x + layout.cell_width + COLUMN_GAP, first_y)
        );
        assert_eq!(layout.position(2), (first_x, first_y + ROW_STEP));
    }

    #[test]
    fn marks_the_selected_entry() {
        let mut out = Vec::new();

        Renderer::default()
            .render(&mut out, &config(&["Home", "Repos"]), 1)
            .unwrap();

        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("  Home"));
        assert!(text.contains("> Repos"));
    }

    #[test]
    fn truncates_status_to_terminal_width() {
        let mut text = String::from("abcdef");

        truncate_to_chars(&mut text, 3);
        assert_eq!(text, "abc");

        truncate_to_chars(&mut text, 10);
        assert_eq!(text, "abc");
    }
}
