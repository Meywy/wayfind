#!/bin/sh
set -eu

prefix="${PREFIX:-$HOME/.local}"
bindir="$prefix/bin"

"${CARGO:-cargo}" build --release
install -d "$bindir"
install -m 755 target/release/wayfind "$bindir/wayfind"

printf 'Installed %s\n\n' "$bindir/wayfind"
printf 'Add this to ~/.zshrc:\n'
printf '  eval "$(wayfind init zsh)"\n\n'
printf 'Add this to ~/.bashrc:\n'
printf '  eval "$(wayfind init bash)"\n\n'
printf 'Add this to ~/.config/fish/config.fish:\n'
printf '  wayfind init fish | source\n'

case ":$PATH:" in
    *":$bindir:"*) ;;
    *) printf '\nAdd %s to your PATH.\n' "$bindir" ;;
esac
