#!/bin/sh
# Preenche versão, URL e hash do tar.gz nos pacotes que o consomem (AUR).
# Uso: scripts/linux/atualizar-pacotes.sh dist/klyn-X.Y.Z-linux-x86_64.tar.gz
set -eu
tarball=${1:?informe o tar.gz gerado por packaging/linux/make-tarball.sh}
root=$(cd "$(dirname "$0")/../.." && pwd)
file=$(basename "$tarball")
version=${file#klyn-}
version=${version%%-linux-*}
sum=$(sha256sum "$tarball" | cut -d' ' -f1)

sed -i "s/^pkgver=.*/pkgver=$version/; s/^sha256sums=.*/sha256sums=('$sum')/" "$root/packaging/arch/PKGBUILD"
echo "Pacotes atualizados para $version ($sum)."
