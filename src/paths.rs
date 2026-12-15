use std::borrow::Cow;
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
    config_dir().map(|dir| dir.join("wayfind").join("config.toml"))
}

fn config_base(xdg: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    xdg.filter(|dir| dir.is_absolute())
        .or_else(|| home.map(|home| home.join(".config")))
}

pub fn expand_tilde(path: &Path) -> PathBuf {
    expand_with(path, home_dir().as_deref())
}

/// Expands `~` and `$VAR` / `${VAR}` in a path spec.
pub fn expand_path(spec: &str) -> PathBuf {
    expand_tilde(Path::new(expand_variables(spec).as_ref()))
}

/// Expands `~` and `$VAR` / `${VAR}` in a shell command.
pub fn expand_command(command: &str) -> String {
    expand_variables(&tilde_in_command(command)).into_owned()
}

/// Replaces `~` with the home directory where a shell would expand it: at the
/// start of a word or after `=`, `:`, `/`, `,`, and whitespace. A `~`
/// followed by more word characters (`~user`, `~root`, `~+`) is left alone.
fn tilde_in_command(command: &str) -> Cow<'_, str> {
    let Some(home) = home_dir() else {
        return Cow::Borrowed(command);
    };
    let home = home.display().to_string();

    let mut expanded = String::new();
    let mut rest = command;
    let mut last_char = None;
    let mut changed = false;

    while let Some(index) = rest.find('~') {
        let (head, tail) = rest.split_at(index);
        let after = &tail[1..];
        let before = head.chars().next_back().or(last_char);

        let starts_word =
            before.is_none_or(|c| c.is_whitespace() || matches!(c, '=' | ':' | '/' | ','));
        let ends_word = after
            .chars()
            .next()
            .is_none_or(|c| c.is_whitespace() || matches!(c, '/' | '=' | ':' | ','));

        expanded.push_str(head);
        if starts_word && ends_word {
            expanded.push_str(&home);
            changed = true;
        } else {
            expanded.push('~');
        }

        last_char = Some('~');
        rest = after;
    }

    if !changed {
        return Cow::Borrowed(command);
    }

    expanded.push_str(rest);
    Cow::Owned(expanded)
}

/// Replaces `$NAME` and `${NAME}` with the environment value. Anything else
/// that starts with `$` (`$?`, `$1`, `${!x}`) is left untouched, so shell
/// constructs like `awk '{print $1}'` survive expansion.
fn expand_variables(text: &str) -> Cow<'_, str> {
    let mut expanded = String::with_capacity(text.len());
    let mut rest = text;
    let mut changed = false;

    while let Some(dollar) = rest.find('$') {
        let (head, tail) = rest.split_at(dollar);
        let after = &tail[1..];

        expanded.push_str(head);
        let Some((name, len)) = variable_name(after) else {
            expanded.push('$');
            rest = after;
            continue;
        };

        match env::var(name) {
            Ok(value) => {
                expanded.push_str(&value);
                changed = true;
            }
            Err(_) => expanded.push_str(&tail[..=len]),
        }
        rest = &after[len..];
    }

    if !changed {
        return Cow::Borrowed(text);
    }

    expanded.push_str(rest);
    Cow::Owned(expanded)
}

/// The `NAME` of a `$NAME` or `${NAME}` reference at the start of `text`, and
/// how many characters of `text` the whole reference spans.
fn variable_name(text: &str) -> Option<(&str, usize)> {
    if let Some(body) = text.strip_prefix('{') {
        let (name, _) = body.split_once('}')?;
        return is_plain_name(name).then_some((name, name.len() + 2));
    }

    let name_len = text
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(text.len());
    let name = &text[..name_len];
    is_plain_name(name).then_some((name, name_len))
}

fn is_plain_name(name: &str) -> bool {
    !name.is_empty()
        && !name.as_bytes()[0].is_ascii_digit()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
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

    #[test]
    fn expand_path_uses_home_and_variables() {
        let Some(home) = home_dir() else {
            return;
        };

        assert_eq!(expand_path("~/Repos"), home.join("Repos"));
        assert_eq!(
            expand_path("$HOME/Repos"),
            home.join("Repos"),
            "braces and plain names both expand"
        );
        assert_eq!(expand_path("${HOME}/Repos"), home.join("Repos"));
    }

    #[test]
    fn expand_command_expands_tildes_at_word_boundaries() {
        let Some(home) = home_dir() else {
            return;
        };
        let home = home.display();

        assert_eq!(
            expand_command("ssh ~/projects/repo"),
            format!("ssh {home}/projects/repo")
        );
        assert_eq!(expand_command("cd ~"), format!("cd {home}"));
        assert_eq!(expand_command("--dir=~/x"), format!("--dir={home}/x"));
        assert_eq!(
            expand_command("cat ~/a ~/b"),
            format!("cat {home}/a {home}/b")
        );
        assert_eq!(expand_command("echo ~user"), "echo ~user");
        assert_eq!(expand_command("echo a~b"), "echo a~b");
    }

    #[test]
    fn expand_command_keeps_shell_expansions_we_cannot_parse() {
        let Some(home) = home_dir() else {
            return;
        };

        assert_eq!(
            expand_command("awk '{print $1}'"),
            "awk '{print $1}'",
            "positional parameters must survive"
        );
        assert_eq!(expand_command("echo $?"), "echo $?");
        assert_eq!(
            expand_command("echo $NOT_SET_WAYFIND"),
            "echo $NOT_SET_WAYFIND"
        );
        assert_eq!(
            expand_command("echo $HOME"),
            format!("echo {}", home.display()),
        );
    }

    #[test]
    fn expand_variables_replaces_only_plain_names() {
        assert_eq!(expand_variables("a${1}b"), "a${1}b");
        assert_eq!(expand_variables("a${}b"), "a${}b");
        assert_eq!(expand_variables("a${!x}b"), "a${!x}b");
        assert_eq!(expand_variables("a${FOO_BAR"), "a${FOO_BAR");
        assert_eq!(expand_variables("$$"), "$$");
    }

    #[test]
    fn tilde_scan_leaves_untouched_input_borrowed() {
        assert!(matches!(tilde_in_command("ls -la"), Cow::Borrowed(_)));
        assert!(matches!(expand_variables("plain text"), Cow::Borrowed(_)));
    }
}
