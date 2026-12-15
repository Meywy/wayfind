# wayfind

Terminal picker for directories and commands. Pick a directory and it `cd`s
there; pick a command and it runs in your shell.

## Install

```sh
cargo install --path .
# or
nix profile install github:Meywy/wayfind
```

Shell hook (zsh/bash):

```sh
eval "$(wayfind init zsh)"
```

fish: `wayfind init fish | source`

## Config

`~/.config/wayfind/config.toml` — run `wayfind --init` to write a template.

```toml
[[entries]]
label = "Repos"
path = "~/Repos"
key = "1"

[[entries]]
label = "SSH"
command = "ssh user@host"
```

`path` (or `dir`) for a directory, `command` (or `cmd`) to run something.
`label` and `key` are optional; `~` and `$VAR` in paths/commands expand.

Keys: `j`/`k` move, `h`/`l` or `Tab` switch box, `Enter` pick, `q` quit.
A bound key picks immediately.
