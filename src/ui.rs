use std::io::{self, Write};

use crossterm::{
    cursor, queue,
    style::{Attribute, Color, ResetColor, SetAttribute, SetForegroundColor},
    terminal::{self, ClearType},
};

use crate::config::Config;

const COLUMN_GAP: u16 = 6;
const ROW_STEP: u16 = 2;
const MIN_LABEL_WIDTH: usize = 10;

pub fn render(stdout: &mut io::Stdout, config: &Config, selected: usize) -> io::Result<()> {
    let columns = config.columns.max(1);
    let rows = config.entries.len().div_ceil(columns);

    let label_width = config
        .entries
        .iter()
        .map(|entry| entry.label.chars().count())
        .max()
        .unwrap_or(MIN_LABEL_WIDTH)
        .max(MIN_LABEL_WIDTH);

    let cell_width = label_width as u16 + 2;
    let grid_width = columns as u16 * cell_width + (columns as u16 - 1) * COLUMN_GAP;
    let block_height = rows as u16 * ROW_STEP + 2;

    let (term_width, term_height) = terminal::size().unwrap_or((80, 24));
    let start_x = term_width.saturating_sub(grid_width) / 2;
    let start_y = term_height.saturating_sub(block_height) / 2;

    queue!(
        stdout,
        terminal::Clear(ClearType::All),
        cursor::MoveTo(0, 0)
    )?;

    for (index, entry) in config.entries.iter().enumerate() {
        let row = (index / columns) as u16;
        let column = (index % columns) as u16;
        let x = start_x + column * (cell_width + COLUMN_GAP);
        let y = start_y + row * ROW_STEP;

        let label: String = entry.label.chars().take(label_width).collect();
        let padded = format!("{:<width$}", label, width = label_width);

        queue!(stdout, cursor::MoveTo(x, y))?;

        if index == selected {
            queue!(
                stdout,
                SetForegroundColor(Color::Cyan),
                SetAttribute(Attribute::Bold)
            )?;
            write!(stdout, "> {padded}")?;
            queue!(stdout, SetAttribute(Attribute::Reset), ResetColor)?;
        } else {
            write!(stdout, "  {padded}")?;
        }
    }

    let status_y = start_y + rows as u16 * ROW_STEP;
    render_status(stdout, config, selected, term_width, status_y)?;

    stdout.flush()
}

fn render_status(
    stdout: &mut io::Stdout,
    config: &Config,
    selected: usize,
    term_width: u16,
    y: u16,
) -> io::Result<()> {
    let path = &config.entries[selected].path;
    let status = format!("{path}  [hjkl / arrows, Enter, q]");
    let x = term_width.saturating_sub(status.chars().count() as u16) / 2;

    queue!(
        stdout,
        cursor::MoveTo(x, y),
        SetForegroundColor(Color::DarkGrey)
    )?;
    write!(stdout, "{status}")?;
    queue!(stdout, ResetColor)
}
