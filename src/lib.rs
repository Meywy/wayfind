mod app;
mod cli;
mod config;
mod paths;
mod ui;

use std::fs;
use std::io;
use std::path::Path;

pub fn run() -> io::Result<()> {
    match cli::parse_args() {
        cli::Command::Help => {
            print!("{}", cli::HELP);
            Ok(())
        }
        cli::Command::Init => {
            let path = config::write_template()?;
            println!("Wrote config template to {}", path.display());
            Ok(())
        }
        cli::Command::Run { out } => {
            let config = config::load();

            if config.entries.is_empty() {
                return Ok(());
            }

            let Some(target) = app::run(&config)? else {
                return Ok(());
            };

            if let Some(out) = out {
                write_output(&out, &target)?;
            }

            Ok(())
        }
    }
}

fn write_output(path: &Path, target: &Path) -> io::Result<()> {
    let mut line = target.to_string_lossy().into_owned();
    line.push('\n');
    fs::write(path, line)
}
