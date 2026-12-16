#!/usr/bin/env bash
# Installe WorkTable pour l'utilisateur courant (sans droits root), depuis l'archive Linux extraite :
#   tar xzf worktable-x86_64-unknown-linux-gnu.tar.gz
#   ./worktable-x86_64-unknown-linux-gnu/install-linux.sh
# - exécutable : ~/.local/bin/worktable (dossier modifiable : la mise à jour depuis l'app fonctionne)
# - lanceur    : ~/.local/share/applications/WorkTable.desktop (nommé comme l'app_id Wayland « WorkTable »)
# - icône      : ~/.local/share/icons/hicolor/256x256/apps/worktable.png
# Relançable sans risque. Les données (~/.local/share/WorkTable) ne sont pas touchées.
set -eu

ici=$(cd "$(dirname "$0")" && pwd)
bin="$HOME/.local/bin"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
icons="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor"

[ -f "$ici/worktable" ] || { echo "worktable introuvable à côté de ce script ($ici)." >&2; exit 1; }

# Un dossier « data » à côté de l'exécutable ferait passer l'app en mode portable.
[ -e "$bin/data" ] && echo "Attention : $bin/data existe, WorkTable y rangerait ses données (mode portable)." >&2

mkdir -p "$bin" "$apps" "$icons/256x256/apps"
install -m 755 "$ici/worktable" "$bin/worktable"
[ -f "$ici/logo.png" ] && install -m 644 "$ici/logo.png" "$icons/256x256/apps/worktable.png"

cat > "$apps/WorkTable.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=WorkTable
Comment=Organisation de travail : tableau de bord, calendrier, mail, messages, notes et fichiers
Exec=$bin/worktable
Icon=worktable
Terminal=false
Categories=Office;
StartupWMClass=WorkTable
EOF

command -v update-desktop-database >/dev/null && update-desktop-database "$apps" || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$icons" || true

echo "WorkTable installé : $bin/worktable"
case ":$PATH:" in *":$bin:"*) ;; *) echo "($bin n'est pas dans le PATH : lancez WorkTable depuis le menu des applications.)" ;; esac
