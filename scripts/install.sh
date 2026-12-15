#!/bin/sh
# Build radiostrap and install it for the current user. No root needed.
# Usage: just install [--uninstall]   (BIN_DIR overrides the target, default ~/.local/bin)
set -eu

bin_dir="${BIN_DIR:-${XDG_BIN_HOME:-$HOME/.local/bin}}"
target="$bin_dir/radiostrap"

if [ "${1:-}" = "--uninstall" ]; then
    rm -f "$target"
    echo "removed $target (config, data and logs are kept)"
    exit 0
fi

if ! command -v cargo >/dev/null 2>&1; then
    echo "error: cargo not found; install Rust from https://rustup.rs" >&2
    exit 1
fi

cd "$(dirname "$0")/.."
cargo build --release --locked
mkdir -p "$bin_dir"
install -m 755 target/release/radiostrap "$target"
echo "installed $target"

case ":$PATH:" in
    *":$bin_dir:"*) ;;
    *) echo "warning: $bin_dir is not in PATH; add it to your shell profile" >&2 ;;
esac
command -v wine >/dev/null 2>&1 || command -v umu-run >/dev/null 2>&1 ||
    echo "warning: neither wine nor umu-run found" >&2
echo "next: radiostrap install && radiostrap run"
