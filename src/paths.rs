use std::env;
use std::path::{Path, PathBuf};

pub fn home_dir() -> Option<PathBuf> {
    env::var_os("HOME").map(PathBuf::from)
}

/// The directory holding the configuration of XDG-aware applications.
pub fn config_dir() -> Option<PathBuf> {
    config_base(
        env::var_os("XDG_CONFIG_HOME").map(PathBuf::from),
        home_dir(),
    )
}

pub fn config_path() -> Option<PathBuf> {
    Some(config_dir()?.join("wayfind").join("config.toml"))
}

fn config_base(xdg: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    xdg.filter(|dir| dir.is_absolute())
        .or_else(|| home.map(|home| home.join(".config")))
}

pub fn expand_tilde(path: &Path) -> PathBuf {
    expand_with(path, home_dir().as_deref())
}

fn expand_with(path: &Path, home: Option<&Path>) -> PathBuf {
    let Ok(rest) = path.strip_prefix("~") else {
        return path.to_path_buf();
    };

    let Some(home) = home else {
        return path.to_path_buf();
    };

    if rest.as_os_str().is_empty() {
        home.to_path_buf()
    } else {
        home.join(rest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_plain_paths_alone() {
        assert_eq!(
            expand_tilde(Path::new("/usr/bin")),
            PathBuf::from("/usr/bin")
        );
        assert_eq!(
            expand_tilde(Path::new("relative/dir")),
            PathBuf::from("relative/dir")
        );
        assert_eq!(
            expand_tilde(Path::new("~user/docs")),
            PathBuf::from("~user/docs")
        );
    }

    #[test]
    fn expands_home_paths_against_the_given_home() {
        let home = Path::new("/home/user");

        assert_eq!(expand_with(Path::new("~"), Some(home)), home);
        assert_eq!(
            expand_with(Path::new("~/Repos"), Some(home)),
            home.join("Repos")
        );
    }

    #[test]
    fn keeps_tilde_when_no_home_is_known() {
        assert_eq!(expand_with(Path::new("~"), None), PathBuf::from("~"));
        assert_eq!(
            expand_with(Path::new("~/Repos"), None),
            PathBuf::from("~/Repos")
        );
    }

    #[test]
    fn config_base_prefers_absolute_xdg_dir() {
        let xdg = PathBuf::from("/custom/config");
        let home = PathBuf::from("/home/user");

        assert_eq!(
            config_base(Some(xdg.clone()), Some(home)),
            Some(xdg.clone())
        );
    }

    #[test]
    fn config_base_ignores_relative_or_empty_xdg_dir() {
        let home = Some(PathBuf::from("/home/user"));
        let expected = Some(PathBuf::from("/home/user/.config"));

        assert_eq!(
            config_base(Some(PathBuf::from("relative")), home.clone()),
            expected
        );
        assert_eq!(config_base(Some(PathBuf::new()), home), expected);
    }

    #[test]
    fn config_base_requires_some_base_dir() {
        assert_eq!(config_base(None, None), None);
    }
}
