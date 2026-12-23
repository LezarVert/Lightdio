#!/usr/bin/env bash
# Publie une version de Lightdio vers GitHub.
#
# Déroulement :
#   - autorise uniquement une modification manuelle de docs/CHANGELOG.md ;
#   - détermine la version à publier (version courante si elle n'a jamais été
#     publiée, sinon bump patch/minor/major ou NEXT_VERSION explicite) ;
#   - met à jour package.json, tauri.conf.json, Cargo.toml et Cargo.lock ;
#   - committe la release et pousse main + le tag v<version> vers Gitea ;
#   - crée un snapshot racine isolé (sans historique Gitea) + le tag sur GitHub.
#
# Options :
#   --dry-run   Affiche le plan sans modifier ni pousser.
#   --help      Affiche cette aide.
#
# Variables :
#   PUBLIC_REMOTE         remote public GitHub (défaut : github)
#   GITEA_REMOTE          remote privé Gitea (défaut : origin)
#   BRANCH                branche à publier (défaut : main)
#   BUMP                  patch | minor | major (défaut : patch)
#   NEXT_VERSION          version explicite x.y.z (prioritaire sur BUMP)
#   TAG                   tag explicite (défaut : v<version cible>)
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
BUMP="${BUMP:-patch}"
NEXT_VERSION="${NEXT_VERSION:-}"
CHANGELOG_PATH="docs/CHANGELOG.md"
DRY_RUN=false
TMP=""
TAG="${TAG:-}"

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
      awk 'NR > 1 && /^set -euo pipefail/ { exit } NR > 1 { sub(/^# ?/, ""); print }' "$0"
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

case "$BUMP" in
  patch|minor|major) ;;
  *)
    echo "BUMP invalide : $BUMP (attendu : patch, minor ou major)." >&2
    exit 1
    ;;
esac

if [ -n "$NEXT_VERSION" ] && ! node -e '
  const v = process.argv[1];
  process.exit(/^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$/.test(v) ? 0 : 1);
' "$NEXT_VERSION"; then
  echo "NEXT_VERSION invalide : $NEXT_VERSION (attendu : x.y.z)." >&2
  exit 1
fi

DIRTY="$(git status --porcelain --untracked-files=normal)"
if [ -n "$DIRTY" ]; then
  if printf '%s\n' "$DIRTY" | grep -qv " $CHANGELOG_PATH\$"; then
    echo "Le dépôt n'est pas propre. Committez ou rangez vos modifications avant de publier." >&2
    echo "Seule une modification de $CHANGELOG_PATH est autorisée." >&2
    git status --short >&2
    exit 1
  fi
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
  echo "Remote privé « $GITEA_REMOTE » introuvable." >&2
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

remote_tag_exists() {
  local url="$1" tag="$2" out
  if ! out="$(git ls-remote --tags "$url" "refs/tags/$tag")"; then
    echo "Impossible de vérifier le tag $tag sur $url" >&2
    return 2
  fi
  [ -n "$out" ]
}

local_tag_sha() {
  git rev-parse --verify --quiet "refs/tags/$1^{commit}" || true
}

# --- Détermination de la version cible -------------------------------------

CURRENT_VERSION="$(node -p "require('$ROOT/src-tauri/tauri.conf.json').version")"
if [ -z "$CURRENT_VERSION" ]; then
  echo "Version introuvable dans src-tauri/tauri.conf.json." >&2
  exit 1
fi

CURRENT_TAG="v$CURRENT_VERSION"
HEAD_SHA="$(git rev-parse HEAD)"
LOCAL_CURRENT_TAG_SHA="$(local_tag_sha "$CURRENT_TAG")"

REMOTE_CURRENT_EXISTS=false
if remote_tag_exists "$REMOTE_URL" "$CURRENT_TAG"; then
  REMOTE_CURRENT_EXISTS=true
else
  status=$?
  if [ "$status" -eq 2 ]; then
    exit 1
  fi
fi

if [ -n "$NEXT_VERSION" ]; then
  TARGET_VERSION="$NEXT_VERSION"
  SOURCE_VERSION="NEXT_VERSION"
elif [ -z "$LOCAL_CURRENT_TAG_SHA" ] && [ "$REMOTE_CURRENT_EXISTS" = false ]; then
  # Version courante jamais publiée (première release ou reprise après échec).
  TARGET_VERSION="$CURRENT_VERSION"
  SOURCE_VERSION="version courante non publiée"
elif [ "$LOCAL_CURRENT_TAG_SHA" = "$HEAD_SHA" ] && [ "$REMOTE_CURRENT_EXISTS" = false ]; then
  # Release interrompue après création du tag local/Gitea mais avant GitHub.
  TARGET_VERSION="$CURRENT_VERSION"
  SOURCE_VERSION="reprise de la version courante"
else
  TARGET_VERSION="$(node -e '
    const [current, bump] = process.argv.slice(1);
    const match = /^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$/.exec(current);
    if (!match) {
      console.error("Version courante invalide : " + current);
      process.exit(1);
    }
    let [major, minor, patch] = match.slice(1).map(Number);
    if (bump === "major") {
      major += 1;
      minor = 0;
      patch = 0;
    } else if (bump === "minor") {
      minor += 1;
      patch = 0;
    } else {
      patch += 1;
    }
    console.log(`${major}.${minor}.${patch}`);
  ' "$CURRENT_VERSION" "$BUMP")"
  SOURCE_VERSION="bump $BUMP"
fi

TAG="${TAG:-v$TARGET_VERSION}"

if ! git check-ref-format "refs/tags/$TAG"; then
  echo "Nom de tag invalide : $TAG" >&2
  exit 1
fi

TARGET_TAG_EXISTS_LOCAL="$(local_tag_sha "$TAG")"
if [ "$TARGET_VERSION" = "$CURRENT_VERSION" ]; then
  if [ -n "$TARGET_TAG_EXISTS_LOCAL" ] && [ "$TARGET_TAG_EXISTS_LOCAL" != "$HEAD_SHA" ]; then
    echo "Le tag $TAG existe déjà localement sur un autre commit ($TARGET_TAG_EXISTS_LOCAL)." >&2
    echo "Incrémentez la version (BUMP=patch|minor|major ou NEXT_VERSION=x.y.z)." >&2
    exit 1
  fi
elif [ -n "$TARGET_TAG_EXISTS_LOCAL" ]; then
  echo "Le tag $TAG existe déjà localement sur $TARGET_TAG_EXISTS_LOCAL." >&2
  echo "Choisissez une autre version avec NEXT_VERSION ou BUMP." >&2
  exit 1
fi

if remote_tag_exists "$REMOTE_URL" "$TAG"; then
  echo "Le tag $TAG existe déjà sur le dépôt public." >&2
  echo "Choisissez une autre version avec NEXT_VERSION ou BUMP." >&2
  exit 1
else
  status=$?
  if [ "$status" -eq 2 ]; then
    exit 1
  fi
fi

REMOTE_SHA=""
if ! REMOTE_HEAD="$(git ls-remote "$REMOTE_URL" "refs/heads/$BRANCH")"; then
  echo "Impossible de contacter le remote public : $REMOTE_URL" >&2
  exit 1
fi
REMOTE_SHA="$(printf '%s\n' "$REMOTE_HEAD" | awk 'NR==1 {print $1}')"

echo "Publication Lightdio $TARGET_VERSION :"
echo "  version courante : $CURRENT_VERSION ($SOURCE_VERSION)"
echo "  version cible    : $TARGET_VERSION"
echo "  branche          : $BRANCH"
echo "  tag              : $TAG"
echo "  Gitea            : $GITEA_REMOTE"
echo "  GitHub           : $REMOTE ($REMOTE_URL)"

if [ "$DRY_RUN" = true ]; then
  if [ "$TARGET_VERSION" != "$CURRENT_VERSION" ]; then
    echo "[dry-run] mise à jour de package.json, tauri.conf.json, Cargo.toml et Cargo.lock vers $TARGET_VERSION"
    echo "[dry-run] commit « chore(release): v$TARGET_VERSION » (avec $CHANGELOG_PATH si modifié)"
  elif [ -n "$DIRTY" ]; then
    echo "[dry-run] commit de $CHANGELOG_PATH avec la version $TARGET_VERSION"
  fi
  if [ -z "$TARGET_TAG_EXISTS_LOCAL" ]; then
    echo "[dry-run] création du tag local $TAG et push de $BRANCH + tag vers $GITEA_REMOTE"
  else
    echo "[dry-run] tag local $TAG déjà présent ; push de $BRANCH + tag vers $GITEA_REMOTE"
  fi
  if [ -n "$REMOTE_SHA" ]; then
    echo "[dry-run] remplacement de $BRANCH sur GitHub (bail sur $REMOTE_SHA) par un snapshot racine + tag $TAG"
  else
    echo "[dry-run] création de $BRANCH sur GitHub par un snapshot racine + tag $TAG"
  fi
  exit 0
fi

# --- Mise à jour des versions et commit de release -------------------------

if [ "$TARGET_VERSION" != "$CURRENT_VERSION" ]; then
  node - "$TARGET_VERSION" "$ROOT/package.json" "$ROOT/src-tauri/tauri.conf.json" <<'NODE'
const fs = require("fs");
const [version, ...files] = process.argv.slice(2);
for (const file of files) {
  const data = JSON.parse(fs.readFileSync(file, "utf8"));
  data.version = version;
  fs.writeFileSync(file, JSON.stringify(data, null, 2) + "\n");
}
NODE

  python3 - "$ROOT/src-tauri/Cargo.toml" "$ROOT/src-tauri/Cargo.lock" "$TARGET_VERSION" <<'PY'
import re
import sys

cargo_toml, cargo_lock, version = sys.argv[1:4]

with open(cargo_toml, encoding="utf-8") as handle:
    lines = handle.readlines()

in_package = False
changed = False
for index, line in enumerate(lines):
    stripped = line.strip()
    if stripped.startswith("["):
        in_package = stripped == "[package]"
        continue
    if in_package and re.match(r"^version\s*=", stripped):
        lines[index] = re.sub(r'"[^"]*"', f'"{version}"', line, count=1)
        changed = True
        break

if not changed:
    raise SystemExit("Impossible de trouver la version dans Cargo.toml")

with open(cargo_toml, "w", encoding="utf-8") as handle:
    handle.writelines(lines)

with open(cargo_lock, encoding="utf-8") as handle:
    lock = handle.read()

lock, count = re.subn(
    r'(?ms)(^\[\[package\]\]\nname = "lightdio"\nversion = ")[^"]+(")',
    lambda match: match.group(1) + version + match.group(2),
    lock,
    count=1,
)

if count != 1:
    raise SystemExit("Impossible de trouver le paquet lightdio dans Cargo.lock")

with open(cargo_lock, "w", encoding="utf-8") as handle:
    handle.write(lock)
PY

  git add package.json src-tauri/tauri.conf.json src-tauri/Cargo.toml src-tauri/Cargo.lock "$CHANGELOG_PATH"
  git commit --quiet -m "chore(release): v$TARGET_VERSION"
elif [ -n "$DIRTY" ]; then
  git add "$CHANGELOG_PATH"
  git commit --quiet -m "chore(release): v$TARGET_VERSION"
fi

if [ -n "$(git status --porcelain --untracked-files=normal)" ]; then
  echo "Le dépôt n'est pas propre après le commit de release." >&2
  git status --short >&2
  exit 1
fi

# --- Snapshot public, tag local/Gitea puis push GitHub ---------------------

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

HEAD_SHA="$(git -C "$ROOT" rev-parse HEAD)"
TARGET_TAG_EXISTS_LOCAL="$(local_tag_sha "$TAG")"
if [ -z "$TARGET_TAG_EXISTS_LOCAL" ]; then
  git -C "$ROOT" tag -a "$TAG" -m "Lightdio $TAG"
  echo "Tag local $TAG créé sur $HEAD_SHA."
elif [ "$TARGET_TAG_EXISTS_LOCAL" != "$HEAD_SHA" ]; then
  echo "Le tag local $TAG pointe sur $TARGET_TAG_EXISTS_LOCAL au lieu de $HEAD_SHA." >&2
  exit 1
else
  echo "Tag local $TAG déjà présent sur HEAD."
fi

if ! git -C "$ROOT" push --quiet "$GITEA_REMOTE" "refs/heads/$BRANCH:refs/heads/$BRANCH"; then
  echo "Impossible de pousser $BRANCH vers $GITEA_REMOTE." >&2
  exit 1
fi

if ! git -C "$ROOT" push --quiet "$GITEA_REMOTE" "refs/tags/$TAG"; then
  echo "Impossible de pousser le tag $TAG vers $GITEA_REMOTE." >&2
  exit 1
fi

echo "  snapshot GitHub  : $SNAPSHOT_SHA (racine, sans historique Gitea)"

if [ -n "$REMOTE_SHA" ]; then
  git -C "$TMP" push --quiet \
    --force-with-lease="refs/heads/$BRANCH:$REMOTE_SHA" \
    "$REMOTE_URL" "HEAD:refs/heads/$BRANCH"
else
  git -C "$TMP" push --quiet "$REMOTE_URL" "HEAD:refs/heads/$BRANCH"
fi

git -C "$TMP" push --quiet "$REMOTE_URL" "refs/tags/$TAG"
echo "Terminé. Le workflow GitHub Actions va construire et publier la release $TAG."
