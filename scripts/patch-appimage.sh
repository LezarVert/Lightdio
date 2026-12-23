#!/usr/bin/env bash
# Ajoute un lanceur de diagnostic à une AppImage Tauri.
#
# Le lanceur remplace AppRun : il vérifie les bibliothèques avant d'exécuter le
# binaire et affiche une boîte de dialogue si le système est incompatible.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APPIMAGE="${1:-}"

if [ -z "$APPIMAGE" ]; then
  APPIMAGE="$(find "$ROOT/src-tauri/target/release/bundle/appimage" -maxdepth 1 -name '*.AppImage' 2>/dev/null | head -n 1 || true)"
fi

if [ -z "$APPIMAGE" ] || [ ! -f "$APPIMAGE" ]; then
  echo "Aucune AppImage à préparer." >&2
  exit 1
fi

APPIMAGE="$(readlink -f "$APPIMAGE")"
TEMP="$(mktemp -d)"
trap 'rm -rf "$TEMP"' EXIT

(
  cd "$TEMP"
  "$APPIMAGE" --appimage-extract >/dev/null
)

# linuxdeploy peut produire des dossiers en 0700. appimagetool refuse alors de
# créer l'AppImage (« Permission denied » pour les autres utilisateurs) : on
# remet des permissions lisibles avant le repackaging.
chmod -R a+rX "$TEMP/squashfs-root"

install -m 755 "$ROOT/scripts/appimage-AppRun.sh" "$TEMP/squashfs-root/AppRun"

TOOL="$(command -v appimagetool || true)"
if [ -z "$TOOL" ]; then
  PLUGIN="$(find "$HOME/.cache/tauri" -maxdepth 1 -name 'linuxdeploy-plugin-appimage*.AppImage' -print -quit 2>/dev/null || true)"
  if [ -n "$PLUGIN" ]; then
    mkdir -p "$TEMP/tool"
    (
      cd "$TEMP/tool"
      "$PLUGIN" --appimage-extract >/dev/null
    )
    TOOL="$TEMP/tool/squashfs-root/usr/bin/appimagetool"
  fi
fi

if [ -z "$TOOL" ] || [ ! -x "$TOOL" ]; then
  echo "appimagetool introuvable : impossible de finaliser l'AppImage." >&2
  exit 1
fi

OUTPUT="$TEMP/Lightdio_final.AppImage"
ARCH=x86_64 "$TOOL" -n "$TEMP/squashfs-root" "$OUTPUT" >/dev/null
mv "$OUTPUT" "$APPIMAGE"
chmod +x "$APPIMAGE"

echo "AppImage préparée avec le lanceur de diagnostic : $APPIMAGE"
