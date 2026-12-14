use std::io;
use std::path::PathBuf;

use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    execute,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};

use crate::config::Config;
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

pub fn run(config: &Config) -> io::Result<Option<PathBuf>> {
    terminal::enable_raw_mode()?;
    let mut guard = TerminalGuard::new();

    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, cursor::Hide)?;

    let mut renderer = ui::Renderer::new();
    let result = event_loop(&mut stdout, &mut renderer, config);

    guard.finish(&mut stdout)?;
    result
}

#[derive(Debug, PartialEq, Eq)]
enum Action {
    Quit,
    Select(usize),
    Move(usize),
    Noop,
}

fn event_loop(
    stdout: &mut io::Stdout,
    renderer: &mut ui::Renderer,
    config: &Config,
) -> io::Result<Option<PathBuf>> {
    let mut selected = 0;

    loop {
        renderer.render(stdout, config, selected)?;

        let Event::Key(key) = event::read()? else {
            continue;
        };

        if key.kind != KeyEventKind::Press {
            continue;
        }

        match action_for(config, selected, key) {
            Action::Quit => return Ok(None),
            Action::Select(index) => {
                return Ok(config.entries.get(index).map(|entry| entry.path.clone()));
            }
            Action::Move(next) => selected = next,
            Action::Noop => {}
        }
    }
}

/// Decides what a key press does, following the picker's rules.
fn action_for(config: &Config, selected: usize, key: KeyEvent) -> Action {
    let last = config.entries.len().saturating_sub(1);

    match key.code {
        KeyCode::Char('q' | 'Q') | KeyCode::Esc => return Action::Quit,
        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            return Action::Quit;
        }
        KeyCode::Enter => return Action::Select(selected),
        _ => {}
    }

    if let Some(index) = config
        .entries
        .iter()
        .position(|entry| entry.key.as_ref().is_some_and(|spec| spec.matches(key)))
    {
        return Action::Select(index);
    }

    match key.code {
        KeyCode::Right | KeyCode::Char('l') => Action::Move(selected.saturating_add(1).min(last)),
        KeyCode::Left | KeyCode::Char('h') => Action::Move(selected.saturating_sub(1)),
        KeyCode::Down | KeyCode::Char('j') => {
            Action::Move(selected.saturating_add(config.columns).min(last))
        }
        KeyCode::Up | KeyCode::Char('k') => Action::Move(selected.saturating_sub(config.columns)),
        _ => Action::Noop,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::config::Entry;

    fn entry(label: &str, key: Option<&str>) -> Entry {
        Entry {
            label: label.to_string(),
            path: PathBuf::from(label),
            key: key.map(|spec| spec.parse().unwrap()),
        }
    }

    fn config(entries: Vec<Entry>) -> Config {
        Config {
            columns: 2,
            entries,
        }
    }

    fn press(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, modifiers)
    }

    #[test]
    fn bound_key_selects_its_entry() {
        let config = config(vec![
            entry("Home", Some("1")),
            entry("Repos", Some("2")),
            entry("Docs", None),
        ]);

        assert_eq!(
            action_for(&config, 0, press(KeyCode::Char('2'), KeyModifiers::NONE)),
            Action::Select(1)
        );
    }

    #[test]
    fn bound_key_ignores_shift() {
        let config = config(vec![entry("Home", Some("f"))]);

        assert_eq!(
            action_for(&config, 0, press(KeyCode::Char('F'), KeyModifiers::SHIFT)),
            Action::Select(0)
        );
    }

    #[test]
    fn navigation_keys_still_move() {
        let config = config(vec![
            entry("A", None),
            entry("B", None),
            entry("C", None),
            entry("D", None),
        ]);

        assert_eq!(
            action_for(&config, 1, press(KeyCode::Char('l'), KeyModifiers::NONE)),
            Action::Move(2)
        );
        assert_eq!(
            action_for(&config, 1, press(KeyCode::Right, KeyModifiers::NONE)),
            Action::Move(2)
        );
        assert_eq!(
            action_for(&config, 1, press(KeyCode::Char('h'), KeyModifiers::NONE)),
            Action::Move(0)
        );
        assert_eq!(
            action_for(&config, 0, press(KeyCode::Left, KeyModifiers::NONE)),
            Action::Move(0)
        );
        assert_eq!(
            action_for(&config, 0, press(KeyCode::Char('j'), KeyModifiers::NONE)),
            Action::Move(2)
        );
        assert_eq!(
            action_for(&config, 2, press(KeyCode::Char('k'), KeyModifiers::NONE)),
            Action::Move(0)
        );
    }

    #[test]
    fn navigation_clamps_to_the_last_entry() {
        let config = config(vec![entry("A", None), entry("B", None), entry("C", None)]);

        assert_eq!(
            action_for(&config, 2, press(KeyCode::Right, KeyModifiers::NONE)),
            Action::Move(2)
        );
        assert_eq!(
            action_for(&config, 2, press(KeyCode::Char('j'), KeyModifiers::NONE)),
            Action::Move(2)
        );
    }

    #[test]
    fn quit_keys_quit_the_picker() {
        let config = config(vec![entry("A", None)]);

        assert_eq!(
            action_for(&config, 0, press(KeyCode::Char('q'), KeyModifiers::NONE)),
            Action::Quit
        );
        assert_eq!(
            action_for(&config, 0, press(KeyCode::Char('Q'), KeyModifiers::NONE)),
            Action::Quit
        );
        assert_eq!(
            action_for(&config, 0, press(KeyCode::Esc, KeyModifiers::NONE)),
            Action::Quit
        );
        assert_eq!(
            action_for(&config, 0, press(KeyCode::Char('c'), KeyModifiers::CONTROL)),
            Action::Quit
        );
    }

    #[test]
    fn enter_selects_the_current_entry() {
        let config = config(vec![entry("A", None), entry("B", None)]);

        assert_eq!(
            action_for(&config, 1, press(KeyCode::Enter, KeyModifiers::NONE)),
            Action::Select(1)
        );
    }

    #[test]
    fn unbound_keys_do_nothing() {
        let config = config(vec![entry("A", Some("1"))]);

        assert_eq!(
            action_for(&config, 0, press(KeyCode::Char('x'), KeyModifiers::NONE)),
            Action::Noop
        );
        assert_eq!(
            action_for(&config, 0, press(KeyCode::Char(' '), KeyModifiers::NONE)),
            Action::Noop
        );
    }
}
