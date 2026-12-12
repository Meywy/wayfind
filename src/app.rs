use std::io;
use std::path::PathBuf;

use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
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

fn event_loop(
    stdout: &mut io::Stdout,
    renderer: &mut ui::Renderer,
    config: &Config,
) -> io::Result<Option<PathBuf>> {
    let columns = config.columns;
    let last = config.entries.len().saturating_sub(1);
    let mut selected = 0;

    loop {
        renderer.render(stdout, config, selected)?;

        let Event::Key(key) = event::read()? else {
            continue;
        };

        if key.kind != KeyEventKind::Press {
            continue;
        }

        match key.code {
            KeyCode::Char('q' | 'Q') | KeyCode::Esc => return Ok(None),
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                return Ok(None);
            }
            KeyCode::Enter => {
                return Ok(config.entries.get(selected).map(|entry| entry.path.clone()));
            }
            KeyCode::Right | KeyCode::Char('l') => selected = (selected + 1).min(last),
            KeyCode::Left | KeyCode::Char('h') => selected = selected.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => {
                selected = selected.saturating_add(columns).min(last);
            }
            KeyCode::Up | KeyCode::Char('k') => selected = selected.saturating_sub(columns),
            _ => {}
        }
    }
}
