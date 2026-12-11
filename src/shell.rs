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
    if [[ -n $target && -d $target ]]; then
      builtin cd -- "$target"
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
        set -l target (cat -- "$out_file")
        rm -f -- "$out_file"
        if test -n "$target"; and test -d "$target"
            builtin cd -- $target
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
