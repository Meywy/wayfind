use std::io;
use std::path::PathBuf;

use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};

use crate::config::Config;
use crate::paths::expand_tilde;
use crate::ui;

pub fn run(config: &Config) -> io::Result<Option<PathBuf>> {
    if config.entries.is_empty() {
        return Ok(None);
    }

    terminal::enable_raw_mode()?;

    let mut stdout = io::stdout();
    if let Err(error) = execute!(stdout, EnterAlternateScreen, cursor::Hide) {
        terminal::disable_raw_mode().ok();
        return Err(error);
    }

    let result = event_loop(&mut stdout, config);

    execute!(stdout, cursor::Show, LeaveAlternateScreen)?;
    terminal::disable_raw_mode()?;
    result
}

fn event_loop(stdout: &mut io::Stdout, config: &Config) -> io::Result<Option<PathBuf>> {
    let columns = config.columns.max(1);
    let count = config.entries.len();
    let mut selected = 0;

    loop {
        ui::render(stdout, config, selected)?;

        let Event::Key(key) = event::read()? else {
            continue;
        };

        if key.kind != KeyEventKind::Press {
            continue;
        }

        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => return Ok(None),
            KeyCode::Enter => {
                let path = expand_tilde(&config.entries[selected].path);
                return Ok(Some(path));
            }
            KeyCode::Right | KeyCode::Char('l') if selected + 1 < count => {
                selected += 1;
            }
            KeyCode::Left | KeyCode::Char('h') if selected > 0 => {
                selected -= 1;
            }
            KeyCode::Down | KeyCode::Char('j') if selected + columns < count => {
                selected += columns;
            }
            KeyCode::Up | KeyCode::Char('k') if selected >= columns => {
                selected -= columns;
            }
            _ => {}
        }
    }
}
