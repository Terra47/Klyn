#!/bin/sh
# Roda DENTRO de um contêiner de distribuição: instala o pacote de /out com o gerenciador da
# distribuição (que resolve as dependências) e confere a integração. Uso: testar-instalacao.sh deb|rpm|tar
set -eu
format=${1:?formato: deb, rpm ou tar}

case "$format" in
  deb)
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    apt-get install -y -qq /out/*.deb >/dev/null
    ;;
  rpm)
    if command -v dnf >/dev/null 2>&1; then
      dnf install -y -q /out/*.rpm
    else
      zypper --non-interactive --no-gpg-checks install /out/*.rpm
    fi
    ;;
  tar)
    # Arch Linux: instala as dependências com o pacman e o tar.gz com o instalador oficial.
    pacman -Sy --noconfirm --needed webkit2gtk-4.1 gtk3 polkit >/dev/null
    mkdir /tmp/klyn && tar -xzf /out/klyn-*-linux-*.tar.gz -C /tmp/klyn --strip-components=1
    (cd /tmp/klyn && ./install.sh --system)
    ;;
  *) echo "formato desconhecido: $format" >&2; exit 2 ;;
esac

bin=/usr/bin
[ "$format" = tar ] && bin=/usr/local/bin
policy=/usr/share/polkit-1/actions/app.klyn.helper.policy

test -x "$bin/klyn-desktop"
test -x "$bin/klyn-helper"
test -f "$policy"
grep -q "$bin/klyn-helper" "$policy"

# O auxiliar de administrador só funciona se o binário e as pastas acima são só do root.
test "$(stat -c %u "$bin/klyn-helper")" = 0
test $(( 0$(stat -c %a "$bin/klyn-helper") & 022 )) -eq 0

# Nenhuma biblioteca pode faltar.
if ldd "$bin/klyn-desktop" | grep -q 'not found'; then
  ldd "$bin/klyn-desktop" | grep 'not found'
  echo "bibliotecas ausentes" >&2
  exit 1
fi
if ldd "$bin/klyn-helper" | grep -q 'not found'; then
  echo "bibliotecas ausentes no auxiliar" >&2
  exit 1
fi

# A ação do polkit existe e exige senha de administrador (não há daemon num contêiner).
grep -q 'id="app.klyn.helper.run"' "$policy"
grep -q '<allow_active>auth_admin</allow_active>' "$policy"

# Modo sem janela: abre o banco do app e termina, sem precisar de tela.
home=$(mktemp -d)
mkdir -p "$home/.local/share/app.klyn.desktop"
HOME=$home "$bin/klyn-desktop" --auto-clean
echo "instalação conferida em $format"
