#!/bin/sh
# Compila e instala o Flatpak do Klyn a partir desta pasta. Precisa de flatpak e flatpak-builder.
# Uso: packaging/flatpak/build-local.sh
set -eu
cd "$(dirname "$0")"
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak-builder --user --force-clean --install-deps-from=flathub --repo=/tmp/klyn-flatpak-repo \
  --install /tmp/klyn-flatpak-build io.github.Terra47.Klyn.yml
echo "Pronto. Rode: flatpak run io.github.Terra47.Klyn"
