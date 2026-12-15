use std::borrow::Cow;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use crossterm::event::{KeyCode, KeyModifiers};
use serde::Deserialize;
use thiserror::Error;

use crate::keys::KeySpec;
use crate::paths::{config_dir, config_path, expand_command, expand_path, expand_tilde};

const TEMPLATE_HEADER: &str = "\
# wayfind configuration
#
# The picker shows two centered boxes: Directories and Commands.
# h j k l or the arrows move within the focused box, Tab or Left/Right
# switch boxes, Enter selects, and Esc or q quits.
";

const TEMPLATE_ENTRIES_HEADER: &str = "
# An entry opens a directory with `path` (or `dir`) or runs a shell command
# with `command` (or `cmd`). `label` is optional and defaults to the last
# directory name or the first word of the command. `section` (or `group`)
# optionally overrides the group it is shown in: `directories` or `commands`.
# Paths and commands may contain `~` and `$ENVIRONMENT_VARIABLES`.
# An entry may also bind a key, for example `key = \"1\"`, to select it right away.
# Navigation keeps its own plain keys: h j k l, the arrows, Tab, Enter, Esc,
# and Ctrl+C cannot be bound; a modified h j k l or q stays bindable.
";

const TEMPLATE_COMMAND_EXAMPLE: &str = "
# A command entry runs in the current shell when you select it, so it can
# also change the directory or set variables:
#
# [[entries]]
# label = \"SSH\"
# command = \"ssh user@host.example.com\"
";

/// Which box an entry belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionKind {
    Directories,
    Commands,
}

impl SectionKind {
    pub fn title(self) -> &'static str {
        match self {
            Self::Directories => "Directories",
            Self::Commands => "Commands",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "dir" | "dirs" | "directory" | "directories" => Some(Self::Directories),
            "cmd" | "cmds" | "command" | "commands" => Some(Self::Commands),
            _ => None,
        }
    }
}

/// What a selected entry does: `cd` into the path, or run the command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryKind {
    Directory(PathBuf),
    Command(String),
}

impl EntryKind {
    fn default_section(&self) -> SectionKind {
        match self {
            Self::Directory(_) => SectionKind::Directories,
            Self::Command(_) => SectionKind::Commands,
        }
    }

    /// The path or command shown in the picker's status line.
    pub fn target(&self) -> Cow<'_, str> {
        match self {
            Self::Directory(path) => Cow::Owned(path.display().to_string()),
            Self::Command(command) => Cow::Borrowed(command),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub label: String,
    pub kind: EntryKind,
    pub section: SectionKind,
    pub key: Option<KeySpec>,
}

impl Entry {
    /// A directory entry whose spec is expanded like in the config file.
    pub fn directory(label: impl Into<String>, spec: &Path) -> Self {
        Self {
            label: label.into(),
            kind: EntryKind::Directory(expand_tilde(spec)),
            section: SectionKind::Directories,
            key: None,
        }
    }

    /// A command entry whose spec is expanded like in the config file.
    #[cfg(test)]
    pub fn command(label: impl Into<String>, spec: &str) -> Self {
        Self {
            label: label.into(),
            kind: EntryKind::Command(expand_command(spec)),
            section: SectionKind::Commands,
            key: None,
        }
    }
}

/// A contiguous group of entries, shown in one box of the picker.
#[derive(Debug)]
pub struct Section<'a> {
    pub title: &'static str,
    pub entries: Vec<&'a Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub entries: Vec<Entry>,
}

impl Config {
    /// The entry groups in display order: directories first, then commands.
    pub fn sections(&self) -> Vec<Section<'_>> {
        [SectionKind::Directories, SectionKind::Commands]
            .into_iter()
            .filter_map(|kind| {
                let entries: Vec<&Entry> =
                    self.entries.iter().filter(|e| e.section == kind).collect();
                (!entries.is_empty()).then_some(Section {
                    title: kind.title(),
                    entries,
                })
            })
            .collect()
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            entries: default_entries(),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RawConfig {
    /// Accepted from older configs; the two-box layout ignores it.
    #[allow(dead_code)]
    columns: usize,
    entries: Vec<RawEntry>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RawEntry {
    label: Option<String>,
    path: Option<String>,
    dir: Option<String>,
    command: Option<String>,
    cmd: Option<String>,
    section: Option<String>,
    group: Option<String>,
    key: Option<String>,
}

/// Failures found while building or validating a loaded configuration.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("entry {label:?} needs exactly one of path, dir, command, or cmd")]
    MissingTarget { label: String },
    #[error("entry {label:?} has more than one of path, dir, command, or cmd")]
    MultipleTargets { label: String },
    #[error("entry {label:?} has unknown section {section:?}; expected directories or commands")]
    UnknownSection { label: String, section: String },
    #[error("entry {label:?} has an invalid key {spec:?}")]
    InvalidKey { label: String, spec: String },
    #[error("entry {label:?} binds the reserved key {spec}")]
    ReservedKey { label: String, spec: String },
    #[error("entries {first:?} and {second:?} both bind key {spec}")]
    DuplicateKey {
        first: String,
        second: String,
        spec: String,
    },
}

/// Loads the configuration, dropping directory entries whose path is gone.
pub fn load() -> Result<Config> {
    build(load_file()?.unwrap_or_default())
}

/// The built-in configuration, used when the config file cannot be loaded.
pub fn fallback() -> Config {
    // The built-in entries bind no keys, so validation cannot fail here.
    build(RawConfig::default()).expect("built-in entries bind no keys")
}

fn build(raw: RawConfig) -> Result<Config> {
    let mut config = Config {
        entries: entries_from_raw(&raw.entries)?,
    };

    config.entries.retain(is_live);
    validate_keys(&config.entries)?;
    Ok(config)
}

fn entries_from_raw(raw: &[RawEntry]) -> Result<Vec<Entry>> {
    if raw.is_empty() {
        return Ok(default_entries());
    }

    raw.iter()
        .enumerate()
        .map(|(index, raw)| entry_from_raw(index, raw))
        .collect()
}

fn entry_from_raw(index: usize, raw: &RawEntry) -> Result<Entry> {
    let RawEntry {
        label,
        path,
        dir,
        command,
        cmd,
        section,
        group,
        key,
    } = raw;

    let targets: Vec<(&str, &str)> = [
        ("path", path),
        ("dir", dir),
        ("command", command),
        ("cmd", cmd),
    ]
    .into_iter()
    .filter_map(|(field, value)| {
        let spec = value.as_deref()?;
        (!spec.trim().is_empty()).then_some((field, spec))
    })
    .collect();

    let name = describe(label, index);
    let (field, spec) = match targets.as_slice() {
        [] => return Err(ConfigError::MissingTarget { label: name }.into()),
        [(field, spec)] => (*field, *spec),
        _ => return Err(ConfigError::MultipleTargets { label: name }.into()),
    };

    let kind = match field {
        "path" | "dir" => EntryKind::Directory(expand_path(spec)),
        _ => EntryKind::Command(expand_command(spec)),
    };

    let section = match section.as_ref().or(group.as_ref()) {
        Some(value) => {
            SectionKind::from_name(value).ok_or_else(|| ConfigError::UnknownSection {
                label: name.clone(),
                section: value.clone(),
            })?
        }
        None => kind.default_section(),
    };

    let key = key
        .as_deref()
        .map(|spec| {
            spec.parse().map_err(|_| ConfigError::InvalidKey {
                label: name.clone(),
                spec: spec.to_owned(),
            })
        })
        .transpose()?;

    Ok(Entry {
        label: label.clone().unwrap_or_else(|| default_label(&kind)),
        kind,
        section,
        key,
    })
}

fn describe(label: &Option<String>, index: usize) -> String {
    label.clone().unwrap_or_else(|| format!("#{}", index + 1))
}

fn default_label(kind: &EntryKind) -> String {
    match kind {
        EntryKind::Directory(path) => path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        ),
        EntryKind::Command(command) => command
            .split_whitespace()
            .next()
            .unwrap_or(command)
            .to_owned(),
    }
}

fn is_live(entry: &Entry) -> bool {
    match &entry.kind {
        EntryKind::Directory(path) => path.is_dir(),
        EntryKind::Command(_) => true,
    }
}

/// The built-in entries as `(label, path spec)`, shared by the defaults and the
/// config template.
fn default_specs() -> Vec<(&'static str, String)> {
    vec![
        ("Home", "~".to_string()),
        ("Repos", "~/Repos".to_string()),
        ("Documents", "~/Documents".to_string()),
        ("Downloads", "~/Downloads".to_string()),
        (
            "Config",
            config_dir()
                .unwrap_or_else(|| PathBuf::from("~/.config"))
                .display()
                .to_string(),
        ),
    ]
}

fn default_entries() -> Vec<Entry> {
    default_specs()
        .into_iter()
        .map(|(label, spec)| Entry::directory(label, Path::new(&spec)))
        .collect()
}

fn template() -> String {
    let mut text = format!("{TEMPLATE_HEADER}{TEMPLATE_ENTRIES_HEADER}");

    for (label, path) in default_specs() {
        let entry = TemplateEntry { label, path };
        let body = toml::to_string(&entry).expect("built-in entries are always serializable");
        text.push_str("\n[[entries]]\n");
        text.push_str(&body);
    }

    text.push_str(TEMPLATE_COMMAND_EXAMPLE);
    text
}

#[derive(serde::Serialize)]
struct TemplateEntry {
    label: &'static str,
    path: String,
}

fn validate_keys(entries: &[Entry]) -> std::result::Result<(), ConfigError> {
    for (index, entry) in entries.iter().enumerate() {
        let Some(key) = &entry.key else {
            continue;
        };

        if is_reserved(key) {
            return Err(ConfigError::ReservedKey {
                label: entry.label.clone(),
                spec: key.to_string(),
            });
        }

        for other in &entries[index + 1..] {
            if other.key.as_ref().is_some_and(|other| other == key) {
                return Err(ConfigError::DuplicateKey {
                    first: entry.label.clone(),
                    second: other.label.clone(),
                    spec: key.to_string(),
                });
            }
        }
    }

    Ok(())
}

/// Whether the picker already uses this key for navigation or quitting.
///
/// Plain characters (no modifiers other than shift) collide with `q`, `h`,
/// `j`, `k`, and `l`; with a modifier those same keys are bindable. The
/// arrow, Enter, Esc, and Tab keys are reserved regardless of modifiers,
/// as is Ctrl+C.
fn is_reserved(key: &KeySpec) -> bool {
    let plain = key.modifiers - KeyModifiers::SHIFT;

    matches!(
        key.code,
        KeyCode::Enter
            | KeyCode::Esc
            | KeyCode::Tab
            | KeyCode::BackTab
            | KeyCode::Left
            | KeyCode::Right
            | KeyCode::Up
            | KeyCode::Down
    ) || (plain.is_empty() && matches!(key.code, KeyCode::Char('q' | 'h' | 'j' | 'k' | 'l')))
        || (key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL))
}

fn load_file() -> Result<Option<RawConfig>> {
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

    fn raw_entry(label: &str, path: &str) -> RawEntry {
        RawEntry {
            label: Some(label.to_string()),
            path: Some(path.to_string()),
            ..Default::default()
        }
    }

    fn build_with(entries: Vec<RawEntry>) -> Result<Config> {
        build(RawConfig {
            columns: 2,
            entries,
        })
    }

    fn entry(label: &str, path: &str) -> Entry {
        Entry::directory(label, Path::new(path))
    }

    fn directory_path(entry: &Entry) -> &Path {
        match &entry.kind {
            EntryKind::Directory(path) => path,
            EntryKind::Command(_) => panic!("expected a directory entry"),
        }
    }

    #[test]
    fn defaults_point_at_the_config_directory() {
        let config = Config::default();

        let expected = config_dir().unwrap_or_else(|| PathBuf::from("~/.config"));
        let config_entry = config.entries.last().unwrap();
        assert_eq!(config_entry.label, "Config");
        assert_eq!(directory_path(config_entry), &expected);
    }

    #[test]
    fn template_round_trips_to_defaults() {
        let raw: RawConfig = toml::from_str(&template()).unwrap();

        assert_eq!(
            entries_from_raw(&raw.entries).unwrap(),
            Config::default().entries
        );
    }

    #[test]
    fn entry_paths_are_expanded_with_home_and_variables() {
        let raw = RawEntry {
            label: Some("Repos".to_string()),
            path: Some("$HOME/Repos".to_string()),
            ..Default::default()
        };
        let entries = entries_from_raw(&[raw]).unwrap();
        let expected = expand_path("$HOME/Repos");

        assert_eq!(directory_path(&entries[0]), &expected);
    }

    #[test]
    fn entry_keys_are_parsed_while_building() {
        let live = tempfile::tempdir().unwrap();
        let mut raw = raw_entry("Home", &live.path().display().to_string());
        raw.key = Some("1".to_string());
        let config = build_with(vec![raw]).unwrap();

        assert_eq!(config.entries[0].key, Some("1".parse().unwrap()));
    }

    #[test]
    fn invalid_entry_keys_are_rejected() {
        let mut raw = raw_entry("Home", "~");
        raw.key = Some("ab".to_string());
        let error = build_with(vec![raw]).unwrap_err();

        assert!(matches!(
            error.downcast_ref::<ConfigError>(),
            Some(ConfigError::InvalidKey { .. })
        ));
    }

    #[test]
    fn entry_without_a_target_is_rejected() {
        let raw = RawEntry {
            label: Some("Nothing".to_string()),
            ..Default::default()
        };
        let error = build_with(vec![raw]).unwrap_err();

        assert!(matches!(
            error.downcast_ref::<ConfigError>(),
            Some(ConfigError::MissingTarget { .. })
        ));
    }

    #[test]
    fn entry_with_two_targets_is_rejected() {
        let raw = RawEntry {
            path: Some("~".to_string()),
            command: Some("true".to_string()),
            ..Default::default()
        };
        let error = build_with(vec![raw]).unwrap_err();

        assert!(matches!(
            error.downcast_ref::<ConfigError>(),
            Some(ConfigError::MultipleTargets { .. })
        ));
    }

    #[test]
    fn dir_and_cmd_aliases_are_accepted() {
        let live = tempfile::tempdir().unwrap();
        let mut dir_entry = RawEntry {
            dir: Some(live.path().display().to_string()),
            ..Default::default()
        };
        let mut cmd = RawEntry {
            cmd: Some("true".to_string()),
            ..Default::default()
        };
        dir_entry.key = Some("1".to_string());
        cmd.key = Some("2".to_string());

        let config = build_with(vec![dir_entry, cmd]).unwrap();

        assert_eq!(config.entries[0].section, SectionKind::Directories);
        assert_eq!(config.entries[1].section, SectionKind::Commands);
    }

    #[test]
    fn command_entries_are_kept_even_when_the_program_is_missing() {
        let raw = RawEntry {
            command: Some("definitely-missing-wayfind-program".to_string()),
            ..Default::default()
        };
        let config = build_with(vec![raw]).unwrap();

        assert_eq!(config.entries.len(), 1);
        assert_eq!(
            config.entries[0].label, "definitely-missing-wayfind-program",
            "the label defaults to the first word"
        );
    }

    #[test]
    fn section_can_be_overridden() {
        let mut raw = RawEntry {
            label: Some("Tunnel".to_string()),
            command: Some("ssh -L 8080:localhost:80 host".to_string()),
            ..Default::default()
        };
        raw.group = Some("directories".to_string());
        let config = build_with(vec![raw]).unwrap();

        assert_eq!(config.entries[0].section, SectionKind::Directories);
        assert_eq!(config.entries[0].label, "Tunnel");
    }

    #[test]
    fn unknown_sections_are_rejected() {
        let mut raw = raw_entry("Home", "~");
        raw.section = Some("favorites".to_string());
        let error = build_with(vec![raw]).unwrap_err();

        assert!(matches!(
            error.downcast_ref::<ConfigError>(),
            Some(ConfigError::UnknownSection { .. })
        ));
    }

    #[test]
    fn modified_navigation_keys_are_bindable() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().display().to_string();

        for spec in ["ctrl-h", "alt-j", "ctrl-q", "ctrl-l"] {
            let mut item = entry("A", &path);
            item.key = Some(spec.parse().unwrap());

            assert!(
                validate_keys(&[item]).is_ok(),
                "{spec} must be bindable because navigation only takes the plain keys"
            );
        }
    }

    #[test]
    fn duplicate_keys_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().display().to_string();
        let mut first = entry("A", &path);
        let mut second = entry("B", &path);
        first.key = Some("1".parse().unwrap());
        second.key = Some("1".parse().unwrap());

        let error = validate_keys(&[first, second]).unwrap_err();

        assert!(matches!(error, ConfigError::DuplicateKey { .. }));
    }

    #[test]
    fn reserved_keys_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().display().to_string();

        for spec in [
            "h", "Q", "enter", "esc", "tab", "backtab", "up", "right", "ctrl-c",
        ] {
            let mut item = entry("A", &path);
            item.key = Some(spec.parse().unwrap());

            let error = validate_keys(&[item]).unwrap_err();

            assert!(
                matches!(error, ConfigError::ReservedKey { .. }),
                "expected {spec} to be reserved"
            );
        }
    }

    #[test]
    fn filtered_entries_cannot_cause_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        let mut live = raw_entry("A", &dir.path().display().to_string());
        let mut dead = raw_entry("B", "/definitely/missing/wayfind");
        live.key = Some("1".parse().unwrap());
        dead.key = Some("1".parse().unwrap());

        let config = build_with(vec![live, dead]).unwrap();

        assert_eq!(config.entries.len(), 1);
    }

    #[test]
    fn unknown_keys_are_rejected() {
        let result: std::result::Result<RawConfig, _> = toml::from_str("colums = 3");

        assert!(result.is_err());
    }

    #[test]
    fn legacy_columns_key_is_accepted_and_ignored() {
        let raw: RawConfig = toml::from_str("columns = 1000").unwrap();

        assert_eq!(
            build(raw).unwrap().entries,
            fallback().entries,
            "an old config with a columns key still loads, and the key has no effect"
        );
    }

    #[test]
    fn empty_entries_use_defaults() {
        let raw = RawConfig {
            columns: 3,
            entries: Vec::new(),
        };

        assert_eq!(
            entries_from_raw(&raw.entries).unwrap(),
            Config::default().entries
        );
    }

    #[test]
    fn sections_group_entries_by_kind_in_display_order() {
        let mut tunnel = Entry::command("Tunnel", "ssh -L 8080:localhost:80 host");
        tunnel.section = SectionKind::Directories;

        let config = Config {
            entries: vec![
                tunnel,
                entry("Home", "~"),
                Entry::command("SSH", "ssh host"),
            ],
        };
        let sections = config.sections();

        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].title, "Directories");
        assert_eq!(
            sections[0]
                .entries
                .iter()
                .map(|e| e.label.as_str())
                .collect::<Vec<_>>(),
            ["Tunnel", "Home"],
            "the section override groups the command with the dirs"
        );
        assert_eq!(sections[1].title, "Commands");
        assert_eq!(sections[1].entries.len(), 1);
    }

    #[test]
    fn fallback_config_binds_no_keys() {
        let config = fallback();

        assert!(config.entries.iter().all(|entry| entry.key.is_none()));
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
