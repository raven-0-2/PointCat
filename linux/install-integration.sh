#!/bin/sh
# Explicit per-user installation. The desktop app never changes the shell.
set -eu
cd "$(dirname "$0")"
case "${1:-}" in
  gnome)
    dest="${XDG_DATA_HOME:-$HOME/.local/share}/gnome-shell/extensions/pointcat@local.pointcat.desktop"
    install -d "$dest/schemas"
    install -m644 gnome/extension.js gnome/metadata.json "$dest/"
    install -m644 gnome/schemas/*.xml "$dest/schemas/"
    glib-compile-schemas --strict "$dest/schemas"
    echo "Sign out and in, then enable PointCat in Extensions."
    ;;
  kde)
    kpackagetool6 --type KWin/Script --install "$PWD/kwin" || kpackagetool6 --type KWin/Script --upgrade "$PWD/kwin"
    echo "Enable PointCat in System Settings > Window Management > KWin Scripts."
    ;;
  *) echo "Usage: sh install-integration.sh gnome|kde" >&2; exit 2;;
esac
