use std::env;
use std::path::PathBuf;

pub fn home_dir() -> Option<PathBuf> {
    env::var_os("HOME").map(PathBuf::from)
}

pub fn config_path() -> Option<PathBuf> {
    if let Some(dir) = env::var_os("XDG_CONFIG_HOME") {
        return Some(PathBuf::from(dir).join("wayfind").join("config.toml"));
    }

    home_dir().map(|home| home.join(".config").join("wayfind").join("config.toml"))
}

pub fn expand_tilde(path: &str) -> PathBuf {
    if path == "~" {
        return home_dir().unwrap_or_else(|| PathBuf::from(path));
    }

    if let Some(rest) = path.strip_prefix("~/") {
        return match home_dir() {
            Some(home) => home.join(rest),
            None => PathBuf::from(path),
        };
    }

    PathBuf::from(path)
}
