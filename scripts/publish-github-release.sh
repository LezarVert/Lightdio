#!/usr/bin/env bash
# Publie les installateurs versionnés dans une release GitHub avec `gh`.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="$(node -p "require('$ROOT/src-tauri/tauri.conf.json').version")"
TAG="${TAG:-v$VERSION}"
RELEASE_DIR="${RELEASE_DIR:-$ROOT/dist/release/$TAG}"

command -v gh >/dev/null 2>&1 || {
  echo "GitHub CLI (gh) est requis : https://cli.github.com/" >&2
  exit 1
}

if [ ! -d "$RELEASE_DIR" ]; then
  echo "Dossier introuvable : $RELEASE_DIR" >&2
  echo "Lancez d’abord make release." >&2
  exit 1
fi

cd "$ROOT"

if gh release view "$TAG" >/dev/null 2>&1; then
  echo "Release $TAG existante : ajout des fichiers…"
  gh release upload "$TAG" "$RELEASE_DIR"/* --clobber
else
  echo "Création de la release $TAG…"
  gh release create "$TAG" "$RELEASE_DIR"/* \
    --title "Lightdio $TAG" \
    --notes-file docs/CHANGELOG.md
fi

echo "Release disponible : $(gh release view "$TAG" --json url -q .url)"
