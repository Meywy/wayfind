mod app;
mod cli;
mod config;
mod paths;
mod shell;
mod ui;

use std::fs;
use std::io;

pub fn run() -> io::Result<()> {
    match cli::parse_args() {
        cli::Command::Help => print!("{}", cli::HELP),
        cli::Command::Shell(shell) => print!("{}", shell.script()),
        cli::Command::Init => {
            let path = config::write_template()?;
            println!("Wrote config template to {}", path.display());
        }
        cli::Command::Invalid(message) => {
            eprintln!("wayfind: {message}\n\n{}", cli::HELP);
            std::process::exit(2);
        }
        cli::Command::Run { out } => {
            let config = config::load();
            let Some(target) = app::run(&config)? else {
                return Ok(());
            };

            if let Some(out) = out {
                fs::write(out, format!("{}\n", target.display()))?;
            }
        }
    }

    Ok(())
}
