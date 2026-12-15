use std::io;
use std::path::PathBuf;

use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    execute,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};

use crate::config::{Config, Entry, EntryKind, Section};
use crate::ui;

struct TerminalGuard {
    active: bool,
}

impl TerminalGuard {
    fn new() -> Self {
        Self { active: true }
    }

    fn finish(&mut self, stdout: &mut io::Stdout) -> io::Result<()> {
        execute!(stdout, cursor::Show, LeaveAlternateScreen)?;
        terminal::disable_raw_mode()?;
        self.active = false;
        Ok(())
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        if !self.active {
            return;
        }

        let mut stdout = io::stdout();
        let _ = execute!(stdout, cursor::Show, LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}

/// What the caller should do with the picked entry.
#[derive(Debug, PartialEq, Eq)]
pub enum Selection {
    Directory(PathBuf),
    Command(String),
}

impl From<&Entry> for Selection {
    fn from(entry: &Entry) -> Self {
        match &entry.kind {
            EntryKind::Directory(path) => Self::Directory(path.clone()),
            EntryKind::Command(command) => Self::Command(command.clone()),
        }
    }
}

pub fn run(config: &Config) -> io::Result<Option<Selection>> {
    terminal::enable_raw_mode()?;
    let mut guard = TerminalGuard::new();

    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, cursor::Hide)?;

    let selection = event_loop(&mut stdout, config);

    // Report a failed terminal restore ahead of the picker's own error: a
    // broken terminal is what the caller has to work around either way.
    let cleanup = guard.finish(&mut stdout);
    cleanup.and(selection)
}

fn event_loop(stdout: &mut io::Stdout, config: &Config) -> io::Result<Option<Selection>> {
    let mut picker = Picker::new(config);

    loop {
        ui::draw(stdout, &picker.sections, picker.cursor())?;

        let Event::Key(key) = event::read()? else {
            continue;
        };

        if key.kind != KeyEventKind::Press {
            continue;
        }

        match picker.action(key) {
            Action::Quit => return Ok(None),
            Action::Select(index) => return Ok(picker.entry(index).map(Selection::from)),
            Action::Move(next) => picker.selected = next,
            Action::Noop => {}
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Action {
    Quit,
    Select(usize),
    Move(usize),
    Noop,
}

/// The picker's view of the configuration: the sections in display order plus
/// the index of the highlighted entry in the flat order across all of them.
struct Picker<'a> {
    sections: Vec<Section<'a>>,
    selected: usize,
}

impl<'a> Picker<'a> {
    fn new(config: &'a Config) -> Self {
        Self {
            sections: config.sections(),
            selected: 0,
        }
    }

    fn entries(&self) -> impl Iterator<Item = &'a Entry> + '_ {
        self.sections
            .iter()
            .flat_map(|section| section.entries.iter().copied())
    }

    fn entry(&self, index: usize) -> Option<&'a Entry> {
        self.entries().nth(index)
    }

    fn cursor(&self) -> ui::Cursor {
        match self.focused() {
            Some((section, (start, _))) => ui::Cursor {
                section,
                row: self.selected - start,
            },
            None => ui::Cursor::default(),
        }
    }

    /// The focused section and its flat index range.
    fn focused(&self) -> Option<(usize, (usize, usize))> {
        let mut start = 0;

        self.sections
            .iter()
            .enumerate()
            .find_map(|(index, section)| {
                let end = start + section.entries.len();
                let focused = (self.selected < end).then_some((index, (start, end)));
                start = end;
                focused
            })
    }

    /// Decides what a key press does.
    ///
    /// `j`/`k` and the up/down arrows move within the focused box, while `h`/`l`,
    /// the left/right arrows, and Tab switch between the boxes, wrapping around.
    /// The plain-character keys (`q`, `h`, `j`, `k`, `l`) act only without
    /// modifiers other than shift, so a modified one stays free for a binding;
    /// the arrow, Enter, Esc, and Tab keys fire regardless of modifiers.
    fn action(&self, key: KeyEvent) -> Action {
        let plain = key.modifiers - KeyModifiers::SHIFT;
        let plain_char = match key.code {
            KeyCode::Char(code) if plain.is_empty() => Some(code.to_ascii_lowercase()),
            _ => None,
        };

        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return Action::Quit;
        }
        if plain_char == Some('q') || key.code == KeyCode::Esc {
            return Action::Quit;
        }
        if key.code == KeyCode::Enter {
            return Action::Select(self.selected);
        }

        let Some((_, (start, end))) = self.focused() else {
            return Action::Noop;
        };

        if let Some(index) = self
            .entries()
            .position(|entry| entry.key.as_ref().is_some_and(|spec| spec.matches(key)))
        {
            return Action::Select(index);
        }

        match (key.code, plain_char) {
            (KeyCode::Down, _) | (KeyCode::Char(_), Some('j')) => {
                Action::Move((self.selected + 1).min(end - 1))
            }
            (KeyCode::Up, _) | (KeyCode::Char(_), Some('k')) => {
                Action::Move(start + (self.selected - start).saturating_sub(1))
            }
            (KeyCode::Right, _) | (KeyCode::Tab, _) | (KeyCode::Char(_), Some('l')) => {
                self.switch_box(true)
            }
            (KeyCode::Left, _) | (KeyCode::BackTab, _) | (KeyCode::Char(_), Some('h')) => {
                self.switch_box(false)
            }
            _ => Action::Noop,
        }
    }

    /// Forward or backward box switch, wrapping around. Lands on the first entry
    /// of the target box; a single box has nothing to switch to.
    fn switch_box(&self, forward: bool) -> Action {
        let Some(current) = self.focused().map(|(index, _)| index) else {
            return Action::Noop;
        };
        if self.sections.len() < 2 {
            return Action::Noop;
        }

        let count = self.sections.len();
        let target = if forward {
            (current + 1) % count
        } else {
            (current + count - 1) % count
        };
        let offset = self.sections[..target]
            .iter()
            .map(|section| section.entries.len())
            .sum();

        Action::Move(offset)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::config::Entry;

    fn dir(label: &str, key: Option<&str>) -> Entry {
        let mut entry = Entry::directory(label, PathBuf::from(label).as_path());
        entry.key = key.map(|spec| spec.parse().unwrap());
        entry
    }

    fn cmd(label: &str, key: Option<&str>) -> Entry {
        let mut entry = Entry::command(label, "true");
        entry.key = key.map(|spec| spec.parse().unwrap());
        entry
    }

    fn config(entries: Vec<Entry>) -> Config {
        Config { entries }
    }

    fn action(config: &Config, selected: usize, key: KeyEvent) -> Action {
        let mut picker = Picker::new(config);
        picker.selected = selected;
        picker.action(key)
    }

    fn press(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, modifiers)
    }

    #[test]
    fn bound_key_selects_its_entry() {
        let config = config(vec![
            dir("Home", Some("1")),
            dir("Repos", Some("2")),
            dir("Docs", None),
        ]);

        assert_eq!(
            action(&config, 0, press(KeyCode::Char('2'), KeyModifiers::NONE)),
            Action::Select(1)
        );
    }

    #[test]
    fn bound_key_ignores_shift() {
        let config = config(vec![dir("Home", Some("f"))]);

        assert_eq!(
            action(&config, 0, press(KeyCode::Char('F'), KeyModifiers::SHIFT)),
            Action::Select(0)
        );
    }

    #[test]
    fn bound_key_uses_the_display_order_across_sections() {
        let config = config(vec![
            dir("Home", None),
            cmd("SSH", Some("s")),
            dir("Docs", None),
        ]);

        assert_eq!(
            action(&config, 0, press(KeyCode::Char('s'), KeyModifiers::NONE)),
            Action::Select(2),
            "SSH is displayed third, after both directories"
        );
    }

    #[test]
    fn j_and_k_move_within_the_focused_box() {
        let config = config(vec![
            dir("A", None),
            dir("B", None),
            dir("C", None),
            cmd("D", None),
        ]);

        assert_eq!(
            action(&config, 0, press(KeyCode::Char('j'), KeyModifiers::NONE)),
            Action::Move(1)
        );
        assert_eq!(
            action(&config, 1, press(KeyCode::Down, KeyModifiers::NONE)),
            Action::Move(2)
        );
        assert_eq!(
            action(&config, 2, press(KeyCode::Char('j'), KeyModifiers::NONE)),
            Action::Move(2),
            "down on the last entry of the box stays put"
        );
        assert_eq!(
            action(&config, 2, press(KeyCode::Char('k'), KeyModifiers::NONE)),
            Action::Move(1)
        );
        assert_eq!(
            action(&config, 0, press(KeyCode::Up, KeyModifiers::NONE)),
            Action::Move(0),
            "up on the first entry of the box stays put"
        );
    }

    #[test]
    fn box_switch_keys_cycle_between_boxes() {
        let config = config(vec![
            dir("A", None),
            dir("B", None),
            cmd("C", None),
            cmd("D", None),
        ]);

        for (code, modifiers) in [
            (KeyCode::Right, KeyModifiers::NONE),
            (KeyCode::Char('l'), KeyModifiers::NONE),
            (KeyCode::Tab, KeyModifiers::NONE),
        ] {
            assert_eq!(
                action(&config, 1, press(code, modifiers)),
                Action::Move(2),
                "forward lands on the first command entry"
            );
        }

        for (code, modifiers) in [
            (KeyCode::Left, KeyModifiers::NONE),
            (KeyCode::Char('h'), KeyModifiers::NONE),
            (KeyCode::BackTab, KeyModifiers::SHIFT),
        ] {
            assert_eq!(
                action(&config, 2, press(code, modifiers)),
                Action::Move(0),
                "backward lands on the first directory entry"
            );
        }

        assert_eq!(
            action(&config, 3, press(KeyCode::Right, KeyModifiers::NONE)),
            Action::Move(0),
            "forward wraps back to the first box"
        );
        assert_eq!(
            action(&config, 0, press(KeyCode::Left, KeyModifiers::NONE)),
            Action::Move(2),
            "backward wraps to the last box"
        );
    }

    #[test]
    fn box_switch_keys_are_noop_with_a_single_box() {
        let config = config(vec![dir("A", None), dir("B", None)]);

        for (code, modifiers) in [
            (KeyCode::Left, KeyModifiers::NONE),
            (KeyCode::Right, KeyModifiers::NONE),
            (KeyCode::Char('h'), KeyModifiers::NONE),
            (KeyCode::Char('l'), KeyModifiers::NONE),
            (KeyCode::Tab, KeyModifiers::NONE),
            (KeyCode::BackTab, KeyModifiers::SHIFT),
        ] {
            assert_eq!(
                action(&config, 0, press(code, modifiers)),
                Action::Noop,
                "{code:?} cannot switch boxes when there is only one"
            );
        }
    }

    #[test]
    fn quit_keys_quit_the_picker() {
        let config = config(vec![dir("A", None)]);

        assert_eq!(
            action(&config, 0, press(KeyCode::Char('q'), KeyModifiers::NONE)),
            Action::Quit
        );
        assert_eq!(
            action(&config, 0, press(KeyCode::Char('Q'), KeyModifiers::NONE)),
            Action::Quit
        );
        assert_eq!(
            action(&config, 0, press(KeyCode::Esc, KeyModifiers::NONE)),
            Action::Quit
        );
        assert_eq!(
            action(&config, 0, press(KeyCode::Char('c'), KeyModifiers::CONTROL)),
            Action::Quit
        );
    }

    #[test]
    fn enter_selects_the_current_entry() {
        let config = config(vec![dir("A", None), dir("B", None)]);

        assert_eq!(
            action(&config, 1, press(KeyCode::Enter, KeyModifiers::NONE)),
            Action::Select(1)
        );
    }

    #[test]
    fn selection_carries_the_entry_target() {
        let directory = dir("Home", None);
        let command = Entry::command("SSH", "ssh host -t zsh");

        assert_eq!(
            Selection::from(&directory),
            Selection::Directory(PathBuf::from("Home"))
        );
        assert_eq!(
            Selection::from(&command),
            Selection::Command("ssh host -t zsh".to_string())
        );
    }

    #[test]
    fn unbound_keys_do_nothing() {
        let config = config(vec![dir("A", Some("1"))]);

        assert_eq!(
            action(&config, 0, press(KeyCode::Char('x'), KeyModifiers::NONE)),
            Action::Noop
        );
        assert_eq!(
            action(&config, 0, press(KeyCode::Char(' '), KeyModifiers::NONE)),
            Action::Noop
        );
    }

    #[test]
    fn modified_navigation_chars_do_not_move() {
        let config = config(vec![
            dir("A", None),
            dir("B", None),
            dir("C", None),
            cmd("D", None),
        ]);

        assert_eq!(
            action(&config, 1, press(KeyCode::Char('l'), KeyModifiers::CONTROL)),
            Action::Noop,
            "Ctrl+L must stay free for a binding"
        );
        assert_eq!(
            action(&config, 1, press(KeyCode::Char('h'), KeyModifiers::ALT)),
            Action::Noop
        );
        assert_eq!(
            action(&config, 1, press(KeyCode::Char('j'), KeyModifiers::CONTROL)),
            Action::Noop
        );
    }

    #[test]
    fn capital_navigation_chars_move() {
        let config = config(vec![dir("A", None), dir("B", None), cmd("C", None)]);

        assert_eq!(
            action(&config, 0, press(KeyCode::Char('L'), KeyModifiers::SHIFT)),
            Action::Move(2),
            "Shift+L must switch boxes like plain l"
        );
        assert_eq!(
            action(&config, 2, press(KeyCode::Char('H'), KeyModifiers::SHIFT)),
            Action::Move(0)
        );
        assert_eq!(
            action(&config, 0, press(KeyCode::Char('J'), KeyModifiers::SHIFT)),
            Action::Move(1),
            "Shift+J must move down like plain j"
        );
    }

    #[test]
    fn arrows_and_esc_ignore_modifiers() {
        let config = config(vec![dir("A", None), dir("B", None), cmd("C", None)]);

        assert_eq!(
            action(&config, 0, press(KeyCode::Right, KeyModifiers::ALT)),
            Action::Move(2)
        );
        assert_eq!(
            action(&config, 0, press(KeyCode::Esc, KeyModifiers::ALT)),
            Action::Quit
        );
    }

    #[test]
    fn modified_q_does_not_quit() {
        let config = config(vec![dir("A", None)]);

        assert_eq!(
            action(&config, 0, press(KeyCode::Char('q'), KeyModifiers::CONTROL)),
            Action::Noop
        );
        assert_eq!(
            action(&config, 0, press(KeyCode::Char('q'), KeyModifiers::ALT)),
            Action::Noop
        );
    }
}
