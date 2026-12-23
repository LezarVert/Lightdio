#!/usr/bin/env bash
# Commande unique de création des releases.
#
# - Linux : build Ubuntu 22.04 dans Docker (deb + AppImage), puis regroupement
#   dans dist/release/v<version>/.
# - Windows (Git Bash / MSYS) : installateur NSIS, puis regroupement.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"

case "$(uname -s)" in
  Linux)
    bash "$ROOT/scripts/build-linux-22.sh"
    ;;
  MINGW*|MSYS*|CYGWIN*)
    cd "$ROOT"
    bash scripts/prepare-mpv.sh
    pnpm tauri build --bundles nsis
    bash scripts/collect-release.sh
    ;;
  *)
    echo "Système non pris en charge par make release : $(uname -s)" >&2
    echo "Utilisez make release-local pour un build local de test." >&2
    exit 1
    ;;
esac
