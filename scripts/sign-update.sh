#!/bin/sh
# Write dist/update-manifest.signed: Ed25519 signature (64 bytes) + JSON listing dist/*.bin.
# Usage: scripts/sign-update.sh VERSION PRIVATE_KEY_PEM
# Fails when the key does not match the public key built into radiostrap.
set -eu

version="$1"
key=$(realpath "$2")
cd "$(dirname "$0")/.."
public_key="$PWD/src/selfupdate/public_key.der"
cd dist

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

separator=""
{
    printf '{"version":"%s","files":[' "$version"
    for file in "radiostrap-$version-"*.bin; do
        [ -f "$file" ] || { echo "error: no dist/radiostrap-$version-*.bin" >&2; exit 1; }
        hash=$(sha256sum "$file" | cut -d' ' -f1)
        printf '%s{"name":"%s","size":%s,"sha256":"%s"}' \
            "$separator" "$file" "$(stat -c %s "$file")" "$hash"
        separator=","
    done
    printf ']}'
} > "$work/manifest.json"

openssl pkeyutl -sign -rawin -inkey "$key" -in "$work/manifest.json" -out "$work/signature"
openssl pkeyutl -verify -rawin -pubin -keyform DER -inkey "$public_key" \
    -in "$work/manifest.json" -sigfile "$work/signature" >&2
cat "$work/signature" "$work/manifest.json" > update-manifest.signed
echo "dist/update-manifest.signed"
