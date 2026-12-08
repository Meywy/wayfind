use std::env;
use std::path::PathBuf;

pub fn home_dir() -> Option<PathBuf> {
    env::var_os("HOME").map(PathBuf::from)
}

pub fn config_path() -> Option<PathBuf> {
    let base = env::var_os("XDG_CONFIG_HOME")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .or_else(|| home_dir().map(|home| home.join(".config")))?;

    Some(base.join("wayfind").join("config.toml"))
}

pub fn expand_tilde(path: &str) -> PathBuf {
    let Some(rest) = path.strip_prefix("~/") else {
        return match path {
            "~" => home_dir().unwrap_or_else(|| path.into()),
            _ => path.into(),
        };
    };

    home_dir()
        .map(|home| home.join(rest))
        .unwrap_or_else(|| path.into())
}
