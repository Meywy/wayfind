use std::fs;
use std::io;
use std::path::PathBuf;

use serde::Deserialize;

use crate::paths::config_path;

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

const DEFAULT_ENTRIES: &[(&str, &str)] = &[
    ("Home", "~"),
    ("Repos", "~/Repos"),
    ("Documents", "~/Documents"),
    ("Downloads", "~/Downloads"),
    ("Config", "~/.config"),
];

#[derive(Debug, Clone, Deserialize)]
pub struct Entry {
    pub label: String,
    pub path: String,
}

#[derive(Debug, Deserialize)]
pub struct Config {
    #[serde(default = "default_columns")]
    pub columns: usize,
    #[serde(default = "default_entries")]
    pub entries: Vec<Entry>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            columns: default_columns(),
            entries: default_entries(),
        }
    }
}

fn default_columns() -> usize {
    2
}

fn default_entries() -> Vec<Entry> {
    DEFAULT_ENTRIES
        .iter()
        .map(|(label, path)| Entry {
            label: label.to_string(),
            path: path.to_string(),
        })
        .collect()
}

pub fn load() -> Config {
    let Some(path) = config_path() else {
        return Config::default();
    };

    let Ok(contents) = fs::read_to_string(path) else {
        return Config::default();
    };

    let Ok(mut config) = toml::from_str::<Config>(&contents) else {
        return Config::default();
    };

    if config.columns == 0 {
        config.columns = default_columns();
    }

    if config.entries.is_empty() {
        config.entries = default_entries();
    }

    config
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
