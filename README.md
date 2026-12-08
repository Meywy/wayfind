# wayfind

A small terminal directory picker. It shows a configurable grid of labeled
directories, lets you move around with `hjkl` or the arrow keys, and prints or
writes the selected path when you press Enter.

## Build

```sh
cargo build --release
```

The binary is written to `target/release/wayfind`.

With Nix:

```sh
nix build
```

## Usage

```sh
wayfind              # open the picker, print the selection on Enter
wayfind --out path   # write the selection to a file instead
wayfind --init       # write a commented config template and exit
```

| Key          | Action                  |
| ------------ | ----------------------- |
| `h` / Left   | Move left               |
| `l` / Right  | Move right              |
| `k` / Up     | Move up                 |
| `j` / Down   | Move down               |
| Enter        | Select the current item |
| `q` / Esc    | Quit without selecting  |

## Configuration

Config lives at `$XDG_CONFIG_HOME/wayfind/config.toml`, falling back to
`~/.config/wayfind/config.toml`. If it does not exist, sensible defaults are
used. Run `wayfind --init` to generate a commented template:

```toml
columns = 2

[[entries]]
label = "Home"
path = "~"

[[entries]]
label = "Repos"
path = "~/Repos"
```

Each `[[entries]]` table takes a `label` shown in the grid and a `path` to
open. Paths may start with `~`.
