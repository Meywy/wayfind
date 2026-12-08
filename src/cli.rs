use std::env;
use std::path::PathBuf;

pub const HELP: &str = "\
wayfind - a small terminal directory picker

Usage:
    wayfind [OPTIONS]

Options:
    -o, --out <FILE>    Write the selected path to FILE
        --init          Write the default config template and exit
    -h, --help          Show this help message
";

pub enum Command {
    Run { out: Option<PathBuf> },
    Init,
    Help,
}

pub fn parse_args() -> Command {
    let mut out = None;
    let mut args = env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-o" | "--out" => out = args.next().map(PathBuf::from),
            "--init" => return Command::Init,
            "-h" | "--help" => return Command::Help,
            _ => {}
        }
    }

    Command::Run { out }
}
