#!/usr/bin/env bash
# Regroupe les installateurs générés dans dist/release/v<version>/ et calcule
# leurs empreintes SHA-256. Utilisé automatiquement par `make release`.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="$(node -p "require('$ROOT/src-tauri/tauri.conf.json').version")"
TARGET="${RELEASE_DIR:-$ROOT/dist/release/v$VERSION}"
TARGET_PARENT="$(dirname "$TARGET")"
mkdir -p "$TARGET_PARENT"
TARGET="$(cd "$TARGET_PARENT" && pwd)/$(basename "$TARGET")"
BUNDLE="${BUNDLE_DIR:-$ROOT/src-tauri/target/release/bundle}"

shopt -s nullglob
files=(
  "$BUNDLE"/deb/*.deb
  "$BUNDLE"/appimage/*.AppImage
  "$BUNDLE"/nsis/*.exe
  "$BUNDLE"/msi/*.msi
  "$BUNDLE"/dmg/*.dmg
)

if [ "${#files[@]}" -eq 0 ]; then
  echo "Aucun installateur trouvé dans $BUNDLE" >&2
  echo "Lancez d'abord make release-local (ou make release)." >&2
  exit 1
fi

rm -rf "$TARGET"
mkdir -p "$TARGET"

for file in "${files[@]}"; do
  cp -f "$file" "$TARGET/"
done

(
  cd "$TARGET"
  sha256sum * > SHA256SUMS
)

echo
echo "Installateurs prêts dans $TARGET :"
ls -lh "$TARGET"
