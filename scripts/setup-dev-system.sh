#!/usr/bin/env bash
# Lightdio — dépendances système pour le développement (Debian/Ubuntu/Mint).
# À lancer une seule fois : sudo bash scripts/setup-dev-system.sh
set -euo pipefail

if [[ $EUID -ne 0 ]]; then
  echo "Ce script doit être lancé avec sudo." >&2
  exit 1
fi

echo "==> Mise à jour de l'index apt"
apt-get update

echo "==> Installation des dépendances de build Tauri + mpv"
apt-get install -y --no-install-recommends \
  build-essential \
  pkg-config \
  curl \
  wget \
  file \
  libssl-dev \
  libgtk-3-dev \
  libwebkit2gtk-4.1-dev \
  libayatana-appindicator3-dev \
  librsvg2-dev \
  libxdo-dev \
  mpv

# Nécessaire uniquement pour exécuter les AppImage (phase 8).
if apt-cache show libfuse2t64 >/dev/null 2>&1; then
  apt-get install -y --no-install-recommends libfuse2t64
elif apt-cache show libfuse2 >/dev/null 2>&1; then
  apt-get install -y --no-install-recommends libfuse2
fi

echo
echo "==> Terminé. Vérification :"
for bin in mpv pkg-config; do
  printf '  %-12s %s\n' "$bin" "$(command -v "$bin" || echo ABSENT)"
done
pkg-config --modversion webkit2gtk-4.1 | sed 's/^/  webkit2gtk-4.1 /'
