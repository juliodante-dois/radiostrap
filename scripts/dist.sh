#!/bin/sh
# Build a release tarball in dist/: binary, LICENSE, README. Prints the path.
# Also leaves the bare binary as dist/<name>.bin, which `radiostrap self-update` downloads.
# Usage: scripts/dist.sh [--no-gui]
set -eu

cd "$(dirname "$0")/.."
flags="--release --locked"
suffix=""
if [ "${1:-}" = "--no-gui" ]; then
    flags="$flags --no-default-features"
    suffix="-cli"
fi

# shellcheck disable=SC2086
cargo build $flags
version=$(cargo pkgid | sed 's/.*[#@]//')
name="radiostrap-$version-$(uname -m)-linux$suffix"
stage="dist/$name"

rm -rf "$stage" "$stage.tar.gz"
mkdir -p "$stage"
install -m 755 target/release/radiostrap "$stage/radiostrap"
cp LICENSE README.md "$stage/"
tar -C dist -czf "$stage.tar.gz" "$name"
mv "$stage/radiostrap" "$stage.bin"
rm -rf "$stage"
(cd dist && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
echo "dist/$name.tar.gz"
