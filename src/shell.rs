#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    Zsh,
    Bash,
    Fish,
}

impl Shell {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "zsh" => Some(Self::Zsh),
            "bash" => Some(Self::Bash),
            "fish" => Some(Self::Fish),
            _ => None,
        }
    }

    pub fn script(self) -> &'static str {
        match self {
            Self::Zsh | Self::Bash => POSIX_HOOK,
            Self::Fish => FISH_HOOK,
        }
    }
}

const POSIX_HOOK: &str = r#"wayfind() {
  if [ "$#" -gt 0 ]; then
    command wayfind "$@"
    return
  fi

  local out_file target
  out_file=$(mktemp) || return 1
  if command wayfind --out "$out_file"; then
    target=$(cat -- "$out_file")
    rm -f -- "$out_file"
    if [[ -n $target ]]; then
      if [[ -d $target ]]; then
        builtin cd -- "$target"
      else
        eval -- "$target"
      fi
    fi
  else
    rm -f -- "$out_file"
    return 1
  fi
}

if [[ $- == *i* && -z ${WAYFIND_DONE:-} ]]; then
  export WAYFIND_DONE=1
  wayfind
fi
"#;

const FISH_HOOK: &str = r#"function wayfind
    if test (count $argv) -gt 0
        command wayfind $argv
        return
    end

    set -l out_file (mktemp) || return 1
    if command wayfind --out "$out_file"
        set -l target (cat -- "$out_file" | string collect)
        rm -f -- "$out_file"
        if test -n "$target"
            if test -d "$target"
                builtin cd -- "$target"
            else
                eval "$target"
            end
        end
    else
        rm -f -- "$out_file"
        return 1
    end
end

if status is-interactive; and not set -q WAYFIND_DONE
    set -gx WAYFIND_DONE 1
    wayfind
end
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shell_script_selects_between_cd_and_eval() {
        for shell in [Shell::Zsh, Shell::Bash, Shell::Fish] {
            let script = shell.script();
            assert!(script.contains("wayfind --out"), "{shell:?} must use --out");
            assert!(
                script.contains("WAYFIND_DONE"),
                "{shell:?} must guard startup"
            );
            assert!(script.contains("cd"), "{shell:?} must cd into directories");
            assert!(
                script.contains("eval"),
                "{shell:?} must eval command entries"
            );
        }
    }

    #[test]
    fn shell_names_round_trip() {
        assert_eq!(Shell::from_name("zsh"), Some(Shell::Zsh));
        assert_eq!(Shell::from_name("bash"), Some(Shell::Bash));
        assert_eq!(Shell::from_name("fish"), Some(Shell::Fish));
        assert_eq!(Shell::from_name("nushell"), None);
    }
}
