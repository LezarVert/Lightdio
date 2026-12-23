#!/usr/bin/env bash
# Build Linux reproductible dans Ubuntu 22.04 (glibc 2.35).
#
# L'image Docker est construite une seule fois puis réutilisée. Les caches
# Cargo, pnpm, Tauri et le dossier target sont partagés entre les builds pour
# éviter de tout retélécharger et recompiler à chaque release.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
HOST_UID="$(id -u)"
HOST_GID="$(id -g)"
PLATFORM="${LIGHTDIO_DOCKER_PLATFORM:-linux/amd64}"
IMAGE_NAME="${LIGHTDIO_BUILDER_IMAGE:-lightdio-linux22-builder}"
DOCKERFILE="$ROOT/scripts/linux22.Dockerfile"

if ! command -v docker >/dev/null 2>&1; then
  echo "Docker est requis pour le build Ubuntu 22.04." >&2
  echo "Installez Docker puis relancez make release." >&2
  exit 1
fi

if ! docker info >/dev/null 2>&1; then
  echo "Docker n'est pas accessible (service arrêté ou droits insuffisants)." >&2
  echo "Vérifiez que votre utilisateur est dans le groupe docker." >&2
  exit 1
fi

IMAGE_TAG="$IMAGE_NAME:$(sha256sum "$DOCKERFILE" | cut -c1-16)"

if ! docker image inspect "$IMAGE_TAG" >/dev/null 2>&1; then
  echo "Construction de l'image de build Ubuntu 22.04 (une seule fois)…"
  docker build --platform "$PLATFORM" -t "$IMAGE_TAG" -f "$DOCKERFILE" "$ROOT/scripts"
fi

BUILD_DIR="$(mktemp -d /tmp/lightdio-linux22.XXXXXX)"
cleanup() {
  rm -rf "$BUILD_DIR" || true
}
trap cleanup EXIT

# On travaille sur une copie propre : les node_modules et le target de la
# machine hôte ne doivent pas contaminer le build Ubuntu 22.04.
tar -C "$ROOT" \
  --exclude=.git \
  --exclude=node_modules \
  --exclude=dist \
  --exclude=src-tauri/target \
  --exclude='src-tauri/binaries/mpv-*' \
  -cf - . | tar -C "$BUILD_DIR" -xf -

CACHE_ROOT="${XDG_CACHE_HOME:-$HOME/.cache}/lightdio-linux22"
TARGET_CACHE="$CACHE_ROOT/target"
HOME_CACHE="$CACHE_ROOT/home"
mkdir -p "$TARGET_CACHE" "$HOME_CACHE"

CARGO_HOME_DIR="${CARGO_HOME:-$HOME/.cargo}"
CARGO_REGISTRY="$CARGO_HOME_DIR/registry"
CARGO_GIT="$CARGO_HOME_DIR/git"
mkdir -p "$CARGO_REGISTRY" "$CARGO_GIT"

if command -v pnpm >/dev/null 2>&1; then
  PNPM_STORE="$(pnpm store path)"
else
  PNPM_STORE="${PNPM_STORE_DIR:-$HOME/.local/share/pnpm/store/v11}"
fi
mkdir -p "$PNPM_STORE"

echo "Build Ubuntu 22.04 (deb + AppImage)…"

docker run --rm \
  --platform "$PLATFORM" \
  --user "$HOST_UID:$HOST_GID" \
  -e HOME=/home/lightdio \
  -e APPIMAGE_EXTRACT_AND_RUN=1 \
  -w /work \
  -v "$BUILD_DIR:/work" \
  -v "$TARGET_CACHE:/work/src-tauri/target" \
  -v "$HOME_CACHE:/home/lightdio" \
  -v "$PNPM_STORE:/pnpm-store" \
  -v "$CARGO_REGISTRY:/usr/local/cargo/registry" \
  -v "$CARGO_GIT:/usr/local/cargo/git" \
  "$IMAGE_TAG" bash -lc '
    set -euo pipefail

    pnpm install --frozen-lockfile --store-dir /pnpm-store
    bash scripts/prepare-mpv.sh

    # Évite de récupérer des installateurs d’une version précédente.
    rm -rf src-tauri/target/release/bundle/deb \
           src-tauri/target/release/bundle/appimage \
           src-tauri/target/release/bundle/nsis \
           src-tauri/target/release/bundle/msi

    pnpm tauri build --bundles deb,appimage
    bash scripts/patch-appimage.sh
    bash scripts/collect-release.sh
  '

mkdir -p "$ROOT/dist/release"
VERSION="$(node -p "require('$ROOT/src-tauri/tauri.conf.json').version")"
rm -rf "$ROOT/dist/release/v$VERSION"
cp -a "$BUILD_DIR/dist/release/v$VERSION" "$ROOT/dist/release/"

echo
echo "Paquets Linux 22.04 prêts dans $ROOT/dist/release/v$VERSION/"
ls -lh "$ROOT/dist/release/v$VERSION"
