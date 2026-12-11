#!/bin/sh
# Instala o Klyn a partir do pacote tar.gz.
#   ./install.sh            instala só para o seu usuário (sem administrador; sem as operações
#                           que exigem administrador, como limpar caches do sistema)
#   sudo ./install.sh --system   instala para todos em /usr/local, com o auxiliar de administrador
#                                (pkexec/polkit) funcionando
set -eu

mode=user
case "${1:-}" in
  "") ;;
  --user) ;;
  --system) mode=system ;;
  -h|--help)
    sed -n '2,6p' "$0" | sed 's/^# \{0,1\}//'
    exit 0
    ;;
  *) echo "Opção desconhecida: $1" >&2; exit 2 ;;
esac

here=$(cd "$(dirname "$0")" && pwd)
for f in klyn-desktop klyn-helper klyn.desktop klyn.png app.klyn.helper.policy; do
  [ -f "$here/$f" ] || { echo "Arquivo ausente no pacote: $f" >&2; exit 1; }
done

if [ "$mode" = system ]; then
  [ "$(id -u)" -eq 0 ] || { echo "Use: sudo ./install.sh --system" >&2; exit 1; }
  bin=/usr/local/bin
  share=/usr/local/share
  install -d -m 755 "$bin" "$share/applications" "$share/icons/hicolor/512x512/apps" /usr/share/polkit-1/actions
  install -m 755 "$here/klyn-desktop" "$bin/klyn-desktop"
  install -m 755 "$here/klyn-helper" "$bin/klyn-helper"
  sed "s#/usr/bin/klyn-helper#$bin/klyn-helper#" "$here/app.klyn.helper.policy" \
    > /usr/share/polkit-1/actions/app.klyn.helper.policy
  chmod 644 /usr/share/polkit-1/actions/app.klyn.helper.policy
else
  [ "$(id -u)" -ne 0 ] || { echo "Rode sem sudo para instalar só para o seu usuário." >&2; exit 1; }
  bin=${HOME}/.local/bin
  share=${XDG_DATA_HOME:-$HOME/.local/share}
  install -d -m 755 "$bin" "$share/applications" "$share/icons/hicolor/512x512/apps"
  install -m 755 "$here/klyn-desktop" "$bin/klyn-desktop"
fi

install -m 644 "$here/klyn.png" "$share/icons/hicolor/512x512/apps/klyn.png"
sed "s#^Exec=klyn-desktop#Exec=$bin/klyn-desktop#" "$here/klyn.desktop" > "$share/applications/klyn.desktop"
chmod 644 "$share/applications/klyn.desktop"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$share/applications" >/dev/null 2>&1 || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t "$share/icons/hicolor" >/dev/null 2>&1 || true

echo "Klyn instalado em $bin."
if [ "$mode" = user ]; then
  echo "Instalação só do usuário: as operações que exigem administrador ficam desativadas."
  echo "Para ativá-las, use: sudo ./install.sh --system"
fi
