use std::env;
use std::path::PathBuf;

use thiserror::Error;

use crate::shell::Shell;

pub const HELP: &str = "\
wayfind - a small terminal directory and command picker

Usage:
    wayfind [OPTIONS]
    wayfind init <SHELL>

Options:
    -o, --out <FILE>    Write the selection to FILE (a path, or a command
                        for the shell hook to eval)
        --init          Write the default config template and exit
    -h, --help          Show this help message

Shells:
    zsh, bash, fish     Print shell integration for eval or source
";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Run { out: Option<PathBuf> },
    Init,
    Shell(Shell),
    Help,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum UsageError {
    #[error("missing value for --out")]
    MissingOutValue,
    #[error("missing shell; expected zsh, bash, or fish")]
    MissingShell,
    #[error("unknown shell: {0}; expected zsh, bash, or fish")]
    UnknownShell(String),
    #[error("unexpected argument: {0}")]
    UnexpectedArgument(String),
}

pub fn parse_args() -> Result<Command, UsageError> {
    parse_args_from(env::args().skip(1))
}

fn parse_args_from(args: impl IntoIterator<Item = String>) -> Result<Command, UsageError> {
    let mut out = None;
    let mut args = args.into_iter();

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "init" => {
                let name = args.next().ok_or(UsageError::MissingShell)?;
                let shell = Shell::from_name(&name).ok_or(UsageError::UnknownShell(name))?;
                if let Some(extra) = args.next() {
                    return Err(UsageError::UnexpectedArgument(extra));
                }
                return Ok(Command::Shell(shell));
            }
            "-o" | "--out" => match args.next() {
                Some(value) => out = Some(PathBuf::from(value)),
                None => return Err(UsageError::MissingOutValue),
            },
            "--init" => return Ok(Command::Init),
            "-h" | "--help" => return Ok(Command::Help),
            other => return Err(UsageError::UnexpectedArgument(other.to_string())),
        }
    }

    Ok(Command::Run { out })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Command, UsageError> {
        parse_args_from(args.iter().map(ToString::to_string))
    }

    #[test]
    fn no_arguments_runs_picker() {
        assert_eq!(parse(&[]), Ok(Command::Run { out: None }));
    }

    #[test]
    fn parses_out_variants() {
        let expected = Ok(Command::Run {
            out: Some(PathBuf::from("selection.txt")),
        });
        assert_eq!(parse(&["--out", "selection.txt"]), expected);
        assert_eq!(parse(&["-o", "selection.txt"]), expected);
    }

    #[test]
    fn later_out_wins() {
        assert_eq!(
            parse(&["-o", "first", "--out", "second"]),
            Ok(Command::Run {
                out: Some(PathBuf::from("second")),
            })
        );
    }

    #[test]
    fn rejects_missing_out_value() {
        assert_eq!(parse(&["--out"]), Err(UsageError::MissingOutValue));
    }

    #[test]
    fn rejects_unknown_arguments() {
        assert_eq!(
            parse(&["--otu"]),
            Err(UsageError::UnexpectedArgument("--otu".to_string()))
        );
    }

    #[test]
    fn parses_shell_commands() {
        assert_eq!(parse(&["init", "zsh"]), Ok(Command::Shell(Shell::Zsh)));
        assert_eq!(parse(&["init", "bash"]), Ok(Command::Shell(Shell::Bash)));
        assert_eq!(parse(&["init", "fish"]), Ok(Command::Shell(Shell::Fish)));
    }

    #[test]
    fn rejects_invalid_shell_commands() {
        assert_eq!(parse(&["init"]), Err(UsageError::MissingShell));
        assert_eq!(
            parse(&["init", "nushell"]),
            Err(UsageError::UnknownShell("nushell".to_string()))
        );
        assert_eq!(
            parse(&["init", "zsh", "extra"]),
            Err(UsageError::UnexpectedArgument("extra".to_string()))
        );
    }

    #[test]
    fn parses_help_and_init_flags() {
        assert_eq!(parse(&["--help"]), Ok(Command::Help));
        assert_eq!(parse(&["-h"]), Ok(Command::Help));
        assert_eq!(parse(&["--init"]), Ok(Command::Init));
    }
}
