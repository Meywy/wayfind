# wayfind

A terminal picker for directories and commands. Picking a directory `cd`s there,
picking a command runs it in the current shell.

## Install

```sh
cargo install --path .
nix profile install github:Meywy/wayfind
```

## Shell setup

```sh
# ~/.zshrc
eval "$(wayfind init zsh)"
# ~/.bashrc
eval "$(wayfind init bash)"
# ~/.config/fish/config.fish
wayfind init fish | source
```

## Keys

`j`/`k` or `↑`/`↓` move, `h`/`l` or `Tab`/`Shift-Tab` switch boxes, `Enter` acts,
`q` quits. Bound keys act immediately.

## Config

`~/.config/wayfind/config.toml` (`$XDG_CONFIG_HOME` respected). Write a template
with `wayfind --init`.

```toml
[[entries]]
label = "Repos"
path = "~/Repos"
key = "1"

[[entries]]
label = "SSH"
command = "ssh user@host"
key = "s"
```

An entry needs `path`/`dir` or `command`/`cmd`. `label` defaults to the path's
last segment or the command's first word. `~` and `$VAR` expand.
