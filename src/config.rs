use std::fmt::Write as _;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Deserializer, Serialize};

use crate::paths::{config_dir, config_path, expand_tilde};

const DEFAULT_COLUMNS: usize = 2;
const MAX_COLUMNS: usize = 16;

const TEMPLATE_HEADER: &str = "\
# wayfind configuration
#
# `columns` is how many entries are shown per row.
";

const TEMPLATE_ENTRIES_HEADER: &str = "
# Every entry has a label displayed in the picker and the path it opens.
# Paths may start with `~` for your home directory.
";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Entry {
    pub label: String,
    #[serde(deserialize_with = "deserialize_path")]
    pub path: PathBuf,
}

impl Entry {
    fn from_spec(label: impl Into<String>, spec: &Path) -> Self {
        Self {
            label: label.into(),
            path: expand_tilde(spec),
        }
    }
}

fn deserialize_path<'de, D>(deserializer: D) -> std::result::Result<PathBuf, D::Error>
where
    D: Deserializer<'de>,
{
    let path = String::deserialize(deserializer)?;
    Ok(expand_tilde(Path::new(&path)))
}

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub columns: usize,
    pub entries: Vec<Entry>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            columns: DEFAULT_COLUMNS,
            entries: default_entries(),
        }
    }
}

fn default_entry_specs() -> [(&'static str, PathBuf); 5] {
    [
        ("Home", PathBuf::from("~")),
        ("Repos", PathBuf::from("~/Repos")),
        ("Documents", PathBuf::from("~/Documents")),
        ("Downloads", PathBuf::from("~/Downloads")),
        (
            "Config",
            config_dir().unwrap_or_else(|| PathBuf::from("~/.config")),
        ),
    ]
}

fn default_entries() -> Vec<Entry> {
    default_entry_specs()
        .into_iter()
        .map(|(label, spec)| Entry::from_spec(label, &spec))
        .collect()
}

fn template() -> String {
    let mut text =
        format!("{TEMPLATE_HEADER}columns = {DEFAULT_COLUMNS}\n{TEMPLATE_ENTRIES_HEADER}");

    for (label, spec) in default_entry_specs() {
        let entry = TemplateEntry {
            label,
            path: spec.display().to_string(),
        };
        let body = toml::to_string(&entry).expect("built-in entries are always serializable");
        let _ = write!(text, "\n[[entries]]\n{body}");
    }

    text
}

#[derive(Serialize)]
struct TemplateEntry {
    label: &'static str,
    path: String,
}

/// Loads the configuration, filtering out entries whose directory is gone.
pub fn load() -> Result<Config> {
    Ok(configured(load_file()?))
}

/// The built-in configuration, used when the config file cannot be loaded.
pub fn fallback() -> Config {
    configured(None)
}

fn configured(config: Option<Config>) -> Config {
    let mut config = apply_defaults(config);
    config.entries.retain(|entry| entry.path.is_dir());
    config
}

fn apply_defaults(config: Option<Config>) -> Config {
    let mut config = config.unwrap_or_default();

    if config.columns == 0 {
        config.columns = DEFAULT_COLUMNS;
    }
    config.columns = config.columns.min(MAX_COLUMNS);

    if config.entries.is_empty() {
        config.entries = default_entries();
    }

    config
}

fn load_file() -> Result<Option<Config>> {
    let Some(path) = config_path() else {
        return Ok(None);
    };

    let contents = match fs::read_to_string(&path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).with_context(|| format!("reading {}", path.display())),
    };

    toml::from_str(&contents)
        .with_context(|| format!("parsing {}", path.display()))
        .map(Some)
}

pub fn write_template() -> Result<PathBuf> {
    let path = config_path().context("could not determine a config directory")?;
    write_template_to(&path)
        .with_context(|| format!("writing config template to {}", path.display()))?;
    Ok(path)
}

fn write_template_to(path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| {
            if error.kind() == io::ErrorKind::AlreadyExists {
                io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    format!(
                        "{} already exists; refusing to overwrite it",
                        path.display()
                    ),
                )
            } else {
                error
            }
        })?;

    file.write_all(template().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(label: &str, path: &str) -> Entry {
        Entry::from_spec(label, Path::new(path))
    }

    #[test]
    fn defaults_point_at_the_config_directory() {
        let config = Config::default();

        assert_eq!(config.columns, DEFAULT_COLUMNS);
        let expected = config_dir().unwrap_or_else(|| PathBuf::from("~/.config"));
        let config_entry = config.entries.last().unwrap();
        assert_eq!(config_entry.label, "Config");
        assert_eq!(config_entry.path, expected);
    }

    #[test]
    fn template_round_trips_to_defaults() {
        let parsed: Config = toml::from_str(&template()).unwrap();
        let defaults = Config::default();

        assert_eq!(parsed.columns, defaults.columns);
        assert_eq!(parsed.entries, defaults.entries);
    }

    #[test]
    fn entry_paths_are_expanded_while_deserializing() {
        let raw = "[[entries]]\nlabel = \"Repos\"\npath = \"~/Repos\"\n";
        let config: Config = toml::from_str(raw).unwrap();

        assert_eq!(config.entries[0].path, expand_tilde(Path::new("~/Repos")));
    }

    #[test]
    fn unknown_keys_are_rejected() {
        let result: std::result::Result<Config, _> = toml::from_str("colums = 3");

        assert!(result.is_err());
    }

    #[test]
    fn zero_columns_use_default() {
        let config = apply_defaults(Some(Config {
            columns: 0,
            entries: vec![entry("A", "~")],
        }));

        assert_eq!(config.columns, DEFAULT_COLUMNS);
        assert_eq!(config.entries, vec![entry("A", "~")]);
    }

    #[test]
    fn columns_are_capped() {
        let config = apply_defaults(Some(Config {
            columns: 1000,
            entries: vec![entry("A", "~")],
        }));

        assert_eq!(config.columns, MAX_COLUMNS);
    }

    #[test]
    fn empty_entries_use_defaults() {
        let config = apply_defaults(Some(Config {
            columns: 3,
            entries: Vec::new(),
        }));

        assert_eq!(config.columns, 3);
        assert_eq!(config.entries, Config::default().entries);
    }

    #[test]
    fn writing_template_refuses_to_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");

        write_template_to(&path).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), template());

        let error = write_template_to(&path).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(&path).unwrap(), template());
    }
}
