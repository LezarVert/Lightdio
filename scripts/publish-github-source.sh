#!/usr/bin/env bash
# Publie un instantané (snapshot) versionné de la branche vers GitHub.
#
# Chaque publication crée un commit racine isolé contenant uniquement l'état
# courant de la branche, attache le tag v<version>, puis remplace la branche du
# dépôt public (force push avec bail). L'historique de développement reste
# uniquement sur Gitea. Le même tag v<version> est aussi créé sur le commit
# local de la branche et poussé vers le remote privé (Gitea) pour identifier
# les versions publiées.
#
#   - --dry-run : prépare le snapshot et affiche les actions sans pousser.
#
# Variables :
#   PUBLIC_REMOTE         nom du remote public (défaut : github)
#   GITEA_REMOTE          remote privé recevant le tag local (défaut : origin)
#   BRANCH                branche à publier (défaut : main)
#   TAG                   tag à créer (défaut : v<version> de tauri.conf.json)
#   GITHUB_REPO           URL à ajouter si le remote public n'existe pas encore
#   PUBLIC_GIT_NAME       nom de l'auteur des commits publics
#   PUBLIC_GIT_EMAIL      e-mail de l'auteur des commits publics
#   PUBLIC_COMMIT_MESSAGE message du commit snapshot
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

REMOTE="${PUBLIC_REMOTE:-github}"
GITEA_REMOTE="${GITEA_REMOTE:-origin}"
BRANCH="${BRANCH:-main}"
VERSION="$(node -p "require('$ROOT/src-tauri/tauri.conf.json').version")"
TAG="${TAG:-v$VERSION}"
DRY_RUN=false
TMP=""

cleanup() {
  if [ -n "$TMP" ] && [ -d "$TMP" ]; then
    rm -rf "$TMP"
  fi
}
trap cleanup EXIT

while [ "$#" -gt 0 ]; do
  case "$1" in
    --dry-run)
      DRY_RUN=true
      ;;
    -h|--help)
      sed -n '2,20p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "Option inconnue : $1" >&2
      echo "Utilisez --help pour voir les options." >&2
      exit 1
      ;;
  esac
  shift
done

if [ -z "$VERSION" ]; then
  echo "Version introuvable dans src-tauri/tauri.conf.json." >&2
  exit 1
fi

if ! git check-ref-format "refs/tags/$TAG"; then
  echo "Nom de tag invalide : $TAG" >&2
  exit 1
fi

if [ -n "$(git status --porcelain --untracked-files=normal)" ]; then
  echo "Le dépôt n'est pas propre. Commitez ou rangez vos modifications avant de publier." >&2
  git status --short >&2
  exit 1
fi

CURRENT_BRANCH="$(git symbolic-ref --quiet --short HEAD || true)"
if [ "$CURRENT_BRANCH" != "$BRANCH" ]; then
  echo "Branche courante : ${CURRENT_BRANCH:-detached HEAD} ; branche à publier : $BRANCH." >&2
  echo "Placez-vous sur $BRANCH ou définissez BRANCH=..." >&2
  exit 1
fi

if ! git rev-parse --verify --quiet "refs/heads/$BRANCH" >/dev/null; then
  echo "Branche locale introuvable : $BRANCH" >&2
  exit 1
fi

if ! git remote get-url "$GITEA_REMOTE" >/dev/null 2>&1; then
  echo "Remote privé « $GITEA_REMOTE » introuvable pour pousser le tag local." >&2
  exit 1
fi

HEAD_SHA="$(git rev-parse HEAD)"
LOCAL_TAG_SHA="$(git rev-parse --verify --quiet "refs/tags/$TAG^{commit}" || true)"
if [ -n "$LOCAL_TAG_SHA" ] && [ "$LOCAL_TAG_SHA" != "$HEAD_SHA" ]; then
  echo "Le tag $TAG existe déjà localement sur un autre commit ($LOCAL_TAG_SHA)." >&2
  echo "Incrémentez la version dans src-tauri/tauri.conf.json avant de publier une nouvelle version." >&2
  exit 1
fi

if git remote get-url "$REMOTE" >/dev/null 2>&1; then
  REMOTE_URL="$(git remote get-url "$REMOTE")"
elif [ -n "${GITHUB_REPO:-}" ]; then
  REMOTE_URL="$GITHUB_REPO"
  if [ "$DRY_RUN" = false ]; then
    git remote add "$REMOTE" "$REMOTE_URL"
  fi
else
  echo "Remote public « $REMOTE » introuvable." >&2
  echo "Ajoutez-le une fois :" >&2
  echo "  git remote add $REMOTE git@github.com:<compte>/Lightdio.git" >&2
  echo "Ou relancez avec GITHUB_REPO=git@github.com:<compte>/Lightdio.git" >&2
  exit 1
fi

REMOTE_SHA=""
if [ "$DRY_RUN" = false ]; then
  if ! REMOTE_HEAD="$(git ls-remote "$REMOTE_URL" "refs/heads/$BRANCH")"; then
    echo "Impossible de contacter le remote public : $REMOTE_URL" >&2
    exit 1
  fi
  REMOTE_SHA="$(printf '%s\n' "$REMOTE_HEAD" | awk 'NR==1 {print $1}')"

  if ! REMOTE_TAG="$(git ls-remote --tags "$REMOTE_URL" "refs/tags/$TAG")"; then
    echo "Impossible de vérifier le tag distant $TAG sur $REMOTE_URL" >&2
    exit 1
  fi
  if [ -n "$REMOTE_TAG" ]; then
    echo "Le tag $TAG existe déjà sur le dépôt public." >&2
    echo "Incrémentez la version dans src-tauri/tauri.conf.json avant de publier une nouvelle version." >&2
    exit 1
  fi
fi

TMP="$(mktemp -d "${TMPDIR:-/tmp}/lightdio-public.XXXXXX")"
git archive --format=tar "$BRANCH" | tar -x -C "$TMP"

GIT_NAME="${PUBLIC_GIT_NAME:-$(git -C "$ROOT" config user.name || echo "Lightdio")}"
GIT_EMAIL="${PUBLIC_GIT_EMAIL:-$(git -C "$ROOT" config user.email || echo "lightdio@users.noreply.github.com")}"

git -C "$TMP" init --quiet -b "$BRANCH"
git -C "$TMP" config user.name "$GIT_NAME"
git -C "$TMP" config user.email "$GIT_EMAIL"
git -C "$TMP" add -A
git -C "$TMP" commit --quiet -m "${PUBLIC_COMMIT_MESSAGE:-Lightdio $TAG}"
SNAPSHOT_SHA="$(git -C "$TMP" rev-parse --short HEAD)"
git -C "$TMP" tag -a "$TAG" -m "Lightdio $TAG"

echo "Publication d'un snapshot vers le remote « $REMOTE » ($REMOTE_URL) :"
echo "  branche : $BRANCH"
echo "  commit  : $SNAPSHOT_SHA (racine, sans historique Gitea)"
echo "  tag     : $TAG"

if [ "$DRY_RUN" = true ]; then
  if [ -n "$REMOTE_SHA" ]; then
    echo "[dry-run] remplacement de $BRANCH (bail sur $REMOTE_SHA) par le snapshot $SNAPSHOT_SHA"
  else
    echo "[dry-run] création de $BRANCH avec le snapshot $SNAPSHOT_SHA"
  fi
  echo "[dry-run] création et poussée du tag $TAG vers GitHub"
  if [ -n "$LOCAL_TAG_SHA" ]; then
    echo "[dry-run] tag local $TAG déjà présent sur HEAD"
  else
    echo "[dry-run] création du tag local $TAG sur $HEAD_SHA et push vers $GITEA_REMOTE"
  fi
  exit 0
fi

if [ -z "$LOCAL_TAG_SHA" ]; then
  git -C "$ROOT" tag -a "$TAG" -m "Lightdio $TAG"
  echo "Tag local $TAG créé sur $HEAD_SHA."
else
  echo "Tag local $TAG déjà présent sur HEAD."
fi

if ! git -C "$ROOT" push --quiet "$GITEA_REMOTE" "refs/tags/$TAG"; then
  echo "Impossible de pousser le tag $TAG vers $GITEA_REMOTE." >&2
  exit 1
fi

if [ -n "$REMOTE_SHA" ]; then
  git -C "$TMP" push --quiet \
    --force-with-lease="refs/heads/$BRANCH:$REMOTE_SHA" \
    "$REMOTE_URL" "HEAD:refs/heads/$BRANCH"
else
  git -C "$TMP" push --quiet "$REMOTE_URL" "HEAD:refs/heads/$BRANCH"
fi

git -C "$TMP" push --quiet "$REMOTE_URL" "refs/tags/$TAG"
echo "Terminé. Le workflow GitHub Actions va construire et publier la release $TAG."
