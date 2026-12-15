//! End-to-end tests for the `wayfind` binary against its public surface.
//!
//! Only the TTY-free commands are covered: the picker itself needs a real
//! terminal and is exercised through the unit-level `action_for` tests.

use std::path::Path;
use std::process::{Command, Output};

fn wayfind(args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_wayfind"));
    command.args(args);
    for (key, value) in env {
        command.env(key, value);
    }
    command.output().expect("wayfind should run")
}

fn stdout_text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr_text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn help_flag_prints_usage() {
    let output = wayfind(&["--help"], &[]);

    assert!(output.status.success());
    assert!(stdout_text(&output).contains("Usage:"));
}

#[test]
fn unknown_argument_exits_with_usage_and_code_two() {
    let output = wayfind(&["--otu"], &[]);

    assert_eq!(output.status.code(), Some(2));
    assert!(stderr_text(&output).contains("unexpected argument"));
    assert!(stderr_text(&output).contains("Usage:"));
}

#[test]
fn init_shell_prints_the_integration_script() {
    let zsh = wayfind(&["init", "zsh"], &[]);

    assert!(zsh.status.success());
    let script = stdout_text(&zsh);
    assert!(script.contains("wayfind --out"), "the hook must use --out");
    assert!(
        script.contains("builtin cd"),
        "the hook must cd into directories"
    );
    assert!(
        script.contains("eval"),
        "the hook must eval command entries"
    );

    let fish = wayfind(&["init", "fish"], &[]);

    assert!(fish.status.success());
    assert!(stdout_text(&fish).contains("function wayfind"));
}

#[test]
fn unknown_shell_exits_with_code_two() {
    let output = wayfind(&["init", "nushell"], &[]);

    assert_eq!(output.status.code(), Some(2));
    assert!(stderr_text(&output).contains("unknown shell"));
}

#[test]
fn write_config_flag_writes_the_template_once() {
    let dir = tempfile::tempdir().unwrap();
    let config_home = dir.path().join("config");
    let env = [
        ("HOME", dir.path().to_str().unwrap()),
        ("XDG_CONFIG_HOME", config_home.to_str().unwrap()),
    ];

    let first = wayfind(&["--init"], &env);
    assert!(first.status.success(), "stderr: {}", stderr_text(&first));
    assert!(stdout_text(&first).contains("Wrote config template to"));

    let written: &Path = &config_home.join("wayfind").join("config.toml");
    let template = std::fs::read_to_string(written).unwrap();
    assert!(template.contains("[[entries]]"));
    assert!(template.contains("label = \"Home\""));

    let second = wayfind(&["--init"], &env);
    assert!(!second.status.success());
    assert!(stderr_text(&second).contains("refusing to overwrite"));
    assert_eq!(std::fs::read_to_string(written).unwrap(), template);
}
