#!/usr/bin/env bash
# Copie le binaire mpv local dans src-tauri/binaries sous le nom attendu par Tauri.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TARGET="$(rustc -vV | sed -n 's/^host: //p' | tr -d '\r')"
DESTINATION="$ROOT/src-tauri/binaries"

mkdir -p "$DESTINATION"

case "$(uname -s)" in
  Linux)
    NAME="mpv-$TARGET"
    SOURCE="$(command -v mpv || true)"
    HELP="Installez mpv (sudo apt install mpv) puis relancez."
    ;;
  Darwin)
    NAME="mpv-$TARGET"
    SOURCE="$(command -v mpv || true)"
    HELP="Installez mpv (brew install mpv) puis relancez."
    ;;
  MINGW*|MSYS*|CYGWIN*)
    NAME="mpv-$TARGET.exe"
    SOURCE="$(command -v mpv.exe || command -v mpv || true)"
    if [ -z "$SOURCE" ] || [ ! -f "$SOURCE" ]; then
      for candidate in \
        "/c/ProgramData/chocolatey/lib/mpvio.install/tools/mpv.exe" \
        "/c/ProgramData/chocolatey/lib/mpv/tools/mpv.exe" \
        "/c/ProgramData/chocolatey/bin/mpv.exe"; do
        if [ -f "$candidate" ]; then
          SOURCE="$candidate"
          break
        fi
      done
    fi
    if [ -z "$SOURCE" ] || [ ! -f "$SOURCE" ]; then
      SOURCE="$(find /c/ProgramData/chocolatey/lib -maxdepth 4 -iname 'mpv.exe' -type f 2>/dev/null | head -n 1 || true)"
    fi
    HELP="Téléchargez un build Windows de mpv et placez mpv.exe dans le PATH."
    ;;
  *)
    echo "Plateforme non prise en charge pour l'embarquement de mpv." >&2
    exit 1
    ;;
esac

if [ -n "${MPV_BINARY:-}" ]; then
  SOURCE="$MPV_BINARY"
fi
SOURCE="${SOURCE%$'\r'}"

if [ -f "$DESTINATION/$NAME" ]; then
  echo "mpv déjà préparé : $DESTINATION/$NAME"
  exit 0
fi

if [ -z "$SOURCE" ] || [ ! -f "$SOURCE" ]; then
  echo "mpv introuvable. $HELP" >&2
  echo "Vous pouvez aussi définir MPV_BINARY=/chemin/vers/mpv." >&2
  exit 1
fi

cp "$SOURCE" "$DESTINATION/$NAME"
chmod +x "$DESTINATION/$NAME"
echo "mpv embarqué : $DESTINATION/$NAME"
