#!/bin/sh
# Monta dist/klyn-<versão>-linux-x86_64.tar.gz a partir dos binários de release.
# Pré-requisito: cargo build --release -p klyn-helper e `pnpm tauri build --no-bundle`.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -n 1)
arch=$(uname -m)
name="klyn-$version-linux-$arch"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
d="$stage/$name"
mkdir -p "$d" "$root/dist"
install -m 755 "$root/target/release/klyn-desktop" "$d/klyn-desktop"
install -m 755 "$root/target/release/klyn-helper" "$d/klyn-helper"
install -m 644 "$root/packaging/linux/klyn.desktop" "$d/klyn.desktop"
install -m 644 "$root/packaging/linux/app.klyn.helper.policy" "$d/app.klyn.helper.policy"
install -m 644 "$root/apps/desktop/src-tauri/icons/icon.png" "$d/klyn.png"
install -m 755 "$root/packaging/linux/install.sh" "$d/install.sh"
install -m 755 "$root/packaging/linux/uninstall.sh" "$d/uninstall.sh"
install -m 644 "$root/LICENSE" "$d/LICENSE"
tar -C "$stage" --owner=0 --group=0 --numeric-owner -czf "$root/dist/$name.tar.gz" "$name"
( cd "$root/dist" && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256" )
echo "dist/$name.tar.gz"
