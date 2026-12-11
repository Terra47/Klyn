#!/bin/sh
# Preenche versão, URL e hash do tar.gz nos pacotes que o consomem (AUR e Flatpak).
# Uso: scripts/linux/atualizar-pacotes.sh dist/klyn-X.Y.Z-linux-x86_64.tar.gz
set -eu
tarball=${1:?informe o tar.gz gerado por packaging/linux/make-tarball.sh}
root=$(cd "$(dirname "$0")/../.." && pwd)
file=$(basename "$tarball")
version=${file#klyn-}
version=${version%%-linux-*}
sum=$(sha256sum "$tarball" | cut -d' ' -f1)
url="https://github.com/Terra47/Klyn/releases/download/v$version/$file"
date=$(date -u +%F)

sed -i "s/^pkgver=.*/pkgver=$version/; s/^sha256sums_x86_64=.*/sha256sums_x86_64=('$sum')/" "$root/packaging/arch/PKGBUILD"
sed -i "s#^\( *url: \).*#\1$url#; s/^\( *sha256: \).*/\1\"$sum\"/" "$root/packaging/flatpak/app.klyn.desktop.yml"
sed -i "s#<release version=\"[^\"]*\" date=\"[^\"]*\" />#<release version=\"$version\" date=\"$date\" />#" \
  "$root/packaging/flatpak/app.klyn.desktop.metainfo.xml"
echo "Pacotes atualizados para $version ($sum)."
