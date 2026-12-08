use std::env;
use std::path::PathBuf;

use crate::shell::Shell;

pub const HELP: &str = "\
wayfind - a small terminal directory picker

Usage:
    wayfind [OPTIONS]
    wayfind init <SHELL>

Options:
    -o, --out <FILE>    Write the selected path to FILE
        --init          Write the default config template and exit
    -h, --help          Show this help message

Shells:
    zsh, bash, fish     Print shell integration for eval or source
";

pub enum Command {
    Run { out: Option<PathBuf> },
    Init,
    Shell(Shell),
    Help,
    Invalid(&'static str),
}

pub fn parse_args() -> Command {
    let mut out = None;
    let mut args = env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "init" => {
                return match args.next().as_deref() {
                    Some(name) => match Shell::from_name(name) {
                        Some(shell) => Command::Shell(shell),
                        None => Command::Invalid("unknown shell; expected zsh, bash, or fish"),
                    },
                    None => Command::Invalid("missing shell; expected zsh, bash, or fish"),
                };
            }
            "-o" | "--out" => out = args.next().map(PathBuf::from),
            "--init" => return Command::Init,
            "-h" | "--help" => return Command::Help,
            _ => {}
        }
    }

    Command::Run { out }
}
