use std::fs;
use std::io;
use std::path::PathBuf;

use serde::Deserialize;

use crate::paths::{config_path, expand_tilde};

pub const TEMPLATE: &str = r#"# wayfind configuration
#
# `columns` is how many entries are shown per row.
columns = 2

# Every entry has a label displayed in the picker and the path it opens.
# Paths may start with `~` for your home directory.

[[entries]]
label = "Home"
path = "~"

[[entries]]
label = "Repos"
path = "~/Repos"

[[entries]]
label = "Documents"
path = "~/Documents"

[[entries]]
label = "Downloads"
path = "~/Downloads"

[[entries]]
label = "Config"
path = "~/.config"
"#;

#[derive(Debug, Clone, Deserialize)]
pub struct Entry {
    pub label: String,
    pub path: String,
}

#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Config {
    pub columns: usize,
    pub entries: Vec<Entry>,
}

impl Default for Config {
    fn default() -> Self {
        let entries = [
            ("Home", "~"),
            ("Repos", "~/Repos"),
            ("Documents", "~/Documents"),
            ("Downloads", "~/Downloads"),
            ("Config", "~/.config"),
        ]
        .into_iter()
        .map(|(label, path)| Entry {
            label: label.into(),
            path: path.into(),
        })
        .collect();

        Config {
            columns: 2,
            entries,
        }
    }
}

pub fn load() -> Config {
    let mut config = load_file().unwrap_or_default();
    let defaults = Config::default();

    if config.columns == 0 {
        config.columns = defaults.columns;
    }

    if config.entries.is_empty() {
        config.entries = defaults.entries;
    }

    config
        .entries
        .retain(|entry| expand_tilde(&entry.path).is_dir());

    config
}

fn load_file() -> Option<Config> {
    let path = config_path()?;
    let contents = fs::read_to_string(path).ok()?;
    toml::from_str(&contents).ok()
}

pub fn write_template() -> io::Result<PathBuf> {
    let path = config_path().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "could not determine a config directory",
        )
    })?;

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    fs::write(&path, TEMPLATE)?;
    Ok(path)
}
