#!/bin/sh
# Regera cargo-sources.json e node-sources.json depois de mudar Cargo.lock ou pnpm-lock.yaml.
# Precisa de flatpak-cargo-generator.py e flatpak-node-generator (github.com/flatpak/flatpak-builder-tools).
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
here="$root/packaging/flatpak"
python3 "${CARGO_GENERATOR:-flatpak-cargo-generator.py}" "$root/Cargo.lock" -o "$here/cargo-sources.json"
flatpak-node-generator -o "$here/node-sources.json" pnpm "$root/pnpm-lock.yaml"
