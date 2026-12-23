# Lightdio

Lecteur de musique de bureau : bibliothèque locale + serveur Navidrome/Subsonic, interface inspirée de Spotify,
léger et rapide, Windows et Linux.

**Statut : phase 8 (packaging) en cours.** Les phases 0 à 7 sont terminées :
bibliothèque locale, lecteur complet, Navidrome/Subsonic, **playlists locales**,
**historique d'écoute**, **raccourcis clavier**, saut des fichiers corrompus,
**écran de premier lancement**, **cache hors-ligne** (téléchargement à l'écoute, badge,
section d'accueil, purge), **catalogue distant fusionné** avec le local (albums, artistes,
recherche), **playlists mixtes local/distant**, **mots de passe dans le trousseau OS**,
**toasts d'erreur** et accessibilité minimale. La phase 8 ajoute le moteur mpv
configurable, les icônes, les notices et les installateurs Linux/Windows. Le plan
complet est dans [docs/PLAN.md](docs/PLAN.md).

## Stack

- **Tauri 2** (Rust) pour la coquille desktop
- **Svelte 5 + TypeScript + Vite** pour l'interface
- **mpv** embarqué (sidecar, piloté en JSON IPC) comme moteur audio
- **SQLite** pour la bibliothèque

## Prérequis (développement)

| Outil | Version | Vérifier |
|---|---|---|
| Rust | ≥ 1.85 (édition 2024) | `cargo --version` |
| Node.js | ≥ 22 LTS | `node --version` |
| pnpm | ≥ 10 | `pnpm --version` |
| mpv | ≥ 0.37 | `mpv --version` |
| Dépendances Tauri | webkit2gtk-4.1, libxdo, librsvg… | `pkg-config --modversion webkit2gtk-4.1` |

## Mise en route

```bash
# 1. Dépendances système (une seule fois, demande le mot de passe)
sudo bash scripts/setup-dev-system.sh

# 2. Dépendances du projet
pnpm install

# 3. Lancer en développement
pnpm tauri dev
```

Les étapes 2 et 3 sont disponibles à partir de la phase 1.

## Tester le binaire release

```bash
make build      # binaire optimisé, sans installateur
make run        # compile puis lance avec tes données réelles
make run-test   # compile et lance avec un profil isolé (~/.cache/lightdio-manuel)
make reset-test # efface ce profil pour repartir de zéro
```

## Packaging

Une seule commande crée tous les installateurs et les regroupe dans
`dist/release/v<version>/` :

```bash
make release
```

- **Linux** : build dans Ubuntu 22.04 via Docker → `.deb` + `.AppImage`
  compatibles Ubuntu 22.04 / Mint 21+.
- **Windows** (depuis Git Bash / MSYS) : installateur `.exe` NSIS.
- Les empreintes `SHA256SUMS` sont générées automatiquement.

La commande construit les formats de la plateforme courante. Le `.exe` Windows
ne peut pas être produit depuis Linux : il faut lancer `make release` sur
Windows, ou laisser la CI GitHub le construire sur un tag `v*`.

Au premier lancement, Docker construit une image de build dédiée. Les fois
suivantes, l'image et les caches (Cargo, pnpm, Tauri et `target`) sont
réutilisés : pas de réinstallation de Node, Rust ou des paquets apt.

Pour un build Linux local rapide, sans Docker :

```bash
make release-local            # .deb + AppImage de la machine courante
make release-local BUNDLES=nsis   # Windows, depuis Windows
```

Un paquet construit sur une distribution récente (Mint 22, Ubuntu 24.04) peut
nécessiter une glibc plus récente et ne pas démarrer sur Ubuntu 22.04. Utiliser
`make release` pour les releases publiques.

`prepare-mpv` accepte aussi un binaire explicite :

```bash
MPV_BINARY=/chemin/vers/mpv make prepare-mpv
```

Si mpv est introuvable au lancement, Lightdio affiche un écran dédié et permet
de choisir le binaire depuis les Réglages. L'AppImage embarque aussi un
diagnostic qui affiche une boîte de dialogue si les bibliothèques manquent,
au lieu de ne rien afficher.

### Releases versionnées

`make release` regroupe automatiquement les installateurs avec leur empreinte
SHA-256 :

```text
dist/release/v0.1.0/
  Lightdio_0.1.0_amd64.deb
  Lightdio_0.1.0_amd64.AppImage
  SHA256SUMS
```

`make release-collect` reste disponible pour regrouper un build local déjà
effectué.

Publication d’une version sur GitHub :

```bash
# Première fois : ajouter le dépôt GitHub comme remote secondaire
git remote add github git@github.com:mon-compte/lightdio.git

# Modifier docs/CHANGELOG.md à la main, puis publier
make publish-public

# Choisir explicitement le type de montée de version
make publish-public BUMP=minor
make publish-public NEXT_VERSION=0.2.0
```

Si le remote `github` n'existe pas encore, il peut aussi être ajouté à la volée :

```bash
GITHUB_REPO=git@github.com:mon-compte/lightdio.git make publish-public
```

`make publish-public` automatise la publication :

- seule une modification non commitée de `docs/CHANGELOG.md` est autorisée
  (le changelog reste rédigé à la main) ;
- si la version courante n'a pas encore été publiée, elle est utilisée telle
  quelle ; sinon la version est montée automatiquement (`patch` par défaut,
  `BUMP=minor|major` ou `NEXT_VERSION=x.y.z`) ;
- la version est mise à jour dans `package.json`, `src-tauri/tauri.conf.json`,
  `src-tauri/Cargo.toml` et `src-tauri/Cargo.lock` ;
- un commit `chore(release): v<version>` est créé puis poussé sur Gitea avec le
  tag `v<version>` ;
- un **commit racine isolé** contenant uniquement l’état de la branche est créé
  avec le même tag, puis `main` et le tag sont poussés sur GitHub (force push
  avec bail).

L’historique de développement complet reste sur Gitea. Les anciennes versions
restent accessibles sur GitHub par leurs tags, mais `main` ne contient que la
dernière version. Le workflow GitHub Actions construit alors les installateurs
Linux/Windows et crée la release. Le même tag `v<version>` existe sur le commit
local, sur Gitea (`origin`, modifiable via `GITEA_REMOTE=...`) et sur le
snapshot GitHub. Gitea reste le remote `origin` pour le travail quotidien.

Publication des installateurs déjà construits sur GitHub (GitHub CLI `gh` connecté) :

```bash
make publish-github
```

Publication sur Gitea :

```bash
export GITEA_URL=https://git.example.com
export GITEA_TOKEN=...
export GITEA_OWNER=mon-compte
export GITEA_REPO=lightdio
make publish-gitea
```

Les paquets ne sont volontairement pas commités dans Git : l’AppImage dépasse
la limite de fichier de nombreux serveurs Git. Les **releases** GitHub/Gitea
sont le bon canal de téléchargement.

## Documentation

- [Plan de développement](docs/PLAN.md)
- [Notes de version](docs/CHANGELOG.md)
- [Composants tiers](docs/THIRD_PARTY_NOTICES.md)

## Licence

GPL-3.0-or-later. Voir [LICENSE](LICENSE) et
[docs/THIRD_PARTY_NOTICES.md](docs/THIRD_PARTY_NOTICES.md).
