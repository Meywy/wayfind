# wayfind

A small terminal directory picker. It shows a configurable grid of labeled
directories, lets you move around with `hjkl` or the arrow keys, and changes
the current shell directory to the selection when you press Enter. Entries can
also bind their own key, so you can jump straight to a folder without walking
the grid.

## Installation

### NixOS / Home Manager

`wayfind` is available as a flake:

```sh
nix build github:Meywy/wayfind
nix profile install github:Meywy/wayfind
```

Add it as a flake input:

```nix
{
  inputs.wayfind.url = "github:Meywy/wayfind";
}
```

Then add the package to your system, Home Manager, or dev shell, for example:

```nix
home.packages = [ inputs.wayfind.packages.${pkgs.system}.default ];
```

### Standard Linux distributions

Build from source:

```sh
cargo build --release
```

Install with Cargo:

```sh
cargo install --path .
```

Or use the install script:

```sh
./install.sh
```

The script installs `${PREFIX:-$HOME/.local}/bin/wayfind` and prints the shell
setup snippets below. Override the destination with `PREFIX`:

```sh
PREFIX="$HOME/.local" ./install.sh
```

## Shell setup

`wayfind init <shell>` prints a wrapper function and startup hook. The hook
only runs in interactive shells and uses `WAYFIND_DONE` so child shells and
subshells do not open the picker again. It writes the selection through a
temporary file, removes the temp file, and only changes directory when
`wayfind` exits successfully and the selected directory still exists.

Add the matching line to your shell configuration and start a new shell.

### Zsh

`~/.zshrc`:

```sh
eval "$(wayfind init zsh)"
```

### Bash

`~/.bashrc`:

```sh
eval "$(wayfind init bash)"
```

### Fish

`~/.config/fish/config.fish`:

```fish
wayfind init fish | source
```

## Usage

```sh
wayfind                # open the picker and cd to the selection
wayfind --out <file>   # write the selection to <file>
wayfind init <shell>   # print shell integration for zsh, bash, or fish
wayfind --init         # write a commented config template and exit
```

Without the shell hook, `wayfind` prints the selected path to stdout. The shell
hooks use `--out` internally so interactive terminal output does not interfere
with the selected path.

| Key          | Action                         |
| ------------ | ------------------------------ |
| `h` / Left   | Move left                      |
| `l` / Right  | Move right                     |
| `k` / Up     | Move up                        |
| `j` / Down   | Move down                      |
| Enter        | Select the current item        |
| Bound key    | Select that entry right away   |
| `q` / Esc    | Quit without selecting         |
| Ctrl+C       | Quit without selecting         |

## Configuration

The config file is resolved in this order:

1. `$XDG_CONFIG_HOME/wayfind/config.toml`
2. `$HOME/.config/wayfind/config.toml`
3. Built-in defaults

Run `wayfind --init` to write a commented template; it refuses to overwrite an
existing config. Each entry has a `label` shown in the picker and a `path` to
open. Paths may start with `~` or `~/`. Entries whose directory does not exist
are skipped, and `columns` is clamped to at most 16.

A bound `key` selects its entry the moment it is pressed, so you can jump
straight to a folder without walking the grid. Navigation keeps its own keys:
`h`, `j`, `k`, `l`, `q`, the arrows, Enter, Esc, and Ctrl+C cannot be bound,
and bound keys must be unique. A spec is a single character (`1`, `f`), a
name (`space`, `tab`, `enter`, `esc`, `up`, `f1` … `f12`), or a name prefixed
with `ctrl-` or `alt-` (`ctrl-g`). Matching ignores the shift modifier, so `a`
fires on both `a` and `A`. `alt-` bindings are best-effort because some
terminals do not report the alt modifier. Bound keys are not shown in the grid
or the status line.

```toml
columns = 2

[[entries]]
label = "Home"
path = "~"
key = "1"

[[entries]]
label = "Repos"
path = "~/Repos"
key = "2"

[[entries]]
label = "Documents"
path = "~/Documents"
```
