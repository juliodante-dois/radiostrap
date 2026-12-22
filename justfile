# Radiostrap task runner. `just` lists recipes.

export PATH := env('HOME') / ".cargo/bin" + ":" + env('PATH') # env_var is deprecated.

default:
    @just --list

# Debug build (target/debug/radiostrap).
debug:
    cargo build

# Optimized release build (target/release/radiostrap).
release:
    cargo build --release --locked

# Release build without the GTK GUI.
release-cli:
    cargo build --release --locked --no-default-features

# Package a release tarball plus checksum into dist/.
dist:
    ./scripts/dist.sh

# Build and install to ~/.local/bin (BIN_DIR overrides).
install:
    ./scripts/install.sh

uninstall:
    ./scripts/install.sh --uninstall

# Everything CI-like: format, lint (both feature sets), tests.
# Dependency policy: advisories, licenses, bans, sources (needs cargo-deny).
deny:
    cargo deny check

check:
    cargo fmt --check
    cargo clippy --all-targets -- -D warnings
    cargo clippy --all-targets --no-default-features -- -D warnings
    cargo test

# Remove build output.
clean:
    cargo clean
    rm -rf dist
