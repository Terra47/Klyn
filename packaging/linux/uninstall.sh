#!/bin/sh
# Remove o Klyn instalado por install.sh. Não apaga as suas preferências nem a quarentena
# (em ~/.local/share/app.klyn.desktop).
#   ./uninstall.sh            remove a instalação do seu usuário
#   sudo ./uninstall.sh --system   remove a instalação em /usr/local
set -eu
if [ "${1:-}" = "--system" ]; then
  [ "$(id -u)" -eq 0 ] || { echo "Use: sudo ./uninstall.sh --system" >&2; exit 1; }
  rm -f /usr/local/bin/klyn-desktop /usr/local/bin/klyn-helper \
    /usr/share/polkit-1/actions/app.klyn.helper.policy \
    /usr/local/share/applications/klyn.desktop \
    /usr/local/share/icons/hicolor/512x512/apps/klyn.png
else
  share=${XDG_DATA_HOME:-$HOME/.local/share}
  rm -f "$HOME/.local/bin/klyn-desktop" "$share/applications/klyn.desktop" \
    "$share/icons/hicolor/512x512/apps/klyn.png"
fi
echo "Klyn removido."
