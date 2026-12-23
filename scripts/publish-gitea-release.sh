#!/usr/bin/env bash
# Publie les installateurs versionnés dans une release Gitea.
#
# Variables :
#   GITEA_URL    ex. https://git.example.com
#   GITEA_TOKEN  jeton avec le droit de gérer les releases
#   GITEA_OWNER  propriétaire du dépôt
#   GITEA_REPO   nom du dépôt
#   TAG          optionnel (défaut : v<version>)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="$(node -p "require('$ROOT/src-tauri/tauri.conf.json').version")"
TAG="${TAG:-v$VERSION}"
RELEASE_DIR="${RELEASE_DIR:-$ROOT/dist/release/$TAG}"

: "${GITEA_URL:?Définissez GITEA_URL}"
: "${GITEA_TOKEN:?Définissez GITEA_TOKEN}"
: "${GITEA_OWNER:?Définissez GITEA_OWNER}"
: "${GITEA_REPO:?Définissez GITEA_REPO}"

if [ ! -d "$RELEASE_DIR" ]; then
  echo "Dossier introuvable : $RELEASE_DIR" >&2
  echo "Lancez d’abord make release." >&2
  exit 1
fi

BASE="${GITEA_URL%/}/api/v1/repos/$GITEA_OWNER/$GITEA_REPO"
AUTH="Authorization: token $GITEA_TOKEN"
SHA="$(git -C "$ROOT" rev-parse HEAD)"

release_id="$(
  curl -fsS -H "$AUTH" "$BASE/releases/tags/$TAG" 2>/dev/null \
    | python3 -c 'import json,sys; print(json.load(sys.stdin).get("id", ""))' \
    || true
)"

if [ -z "$release_id" ]; then
  BODY_FILE="${BODY_FILE:-$ROOT/docs/CHANGELOG.md}"
  payload="$(
    TAG="$TAG" SHA="$SHA" BODY_FILE="$BODY_FILE" python3 - <<'PY'
import json, os
body = ""
path = os.environ.get("BODY_FILE", "")
if path and os.path.isfile(path):
    with open(path, encoding="utf-8") as handle:
        body = handle.read()
print(json.dumps({
    "tag_name": os.environ["TAG"],
    "name": f"Lightdio {os.environ['TAG']}",
    "body": body or f"Installateurs Lightdio {os.environ['TAG']}.",
    "draft": False,
    "prerelease": False,
    "target_commitish": os.environ["SHA"],
}))
PY
  )"

  echo "Création de la release $TAG…"
  release_id="$(
    curl -fsS -X POST -H "$AUTH" -H "Content-Type: application/json" \
      -d "$payload" "$BASE/releases" \
      | python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])'
  )"
fi

existing="$(
  curl -fsS -H "$AUTH" "$BASE/releases/$release_id" \
    | python3 -c 'import json,sys; print("\n".join(a.get("name", "") for a in json.load(sys.stdin).get("assets", [])))'
)"

for file in "$RELEASE_DIR"/*; do
  [ -f "$file" ] || continue
  name="$(basename "$file")"
  if printf '%s\n' "$existing" | grep -Fxq "$name"; then
    echo "déjà présent : $name"
    continue
  fi

  encoded="$(python3 -c 'import sys, urllib.parse; print(urllib.parse.quote(sys.argv[1]))' "$name")"
  echo "envoi : $name"
  curl -fsS -X POST -H "$AUTH" \
    -F "attachment=@$file" \
    "$BASE/releases/$release_id/assets?name=$encoded" \
    >/dev/null
done

echo "Release disponible : ${GITEA_URL%/}/$GITEA_OWNER/$GITEA_REPO/releases/tag/$TAG"
