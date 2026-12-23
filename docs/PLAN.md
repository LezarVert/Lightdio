# Lightdio — Stack technique & plan de développement

> Lecteur de musique local + serveur (Navidrome/Subsonic) avec une UI inspirée de Spotify.
> Objectif : **léger, rapide, tous formats, Windows + Linux**.
> Démarrage à zéro : aucun code repris de l'ancien projet.

---

## 1. Nom du projet

**Lightdio** — `light` + `audio`. Court, unique, cohérent avec la promesse (léger + son), et déjà le nom du dossier.

- repo : `lightdio`
- identifiant Tauri / bundle : `com.lightdio.app` → `lightdio`
- binaire : `lightdio`
- base de données : `lightdio.db`

Alternatives conservées pour mémoire (renommer plus tard coûte du temps : identifiants, chemins de config, base de données) :

| Nom | Sens | Remarque |
|---|---|---|
| **Onde** | onde sonore | très court, très propre, un peu pris |
| **Houle** | mouvement de la mer | évocateur, rare |
| **Timbre** | couleur du son | métier, mais déjà utilisé par une app audio |
| **Sillage** | trace laissée | joli, moins « tech » |
| **Riff** | motif musical | punchy, très générique |

**Décisions actées :**

| Sujet | Décision |
|---|---|
| Nom | **Lightdio** |
| Licence | **GPL-3.0-or-later** |
| Moteur audio | **mpv embarqué** (sidecar, JSON IPC) |
| Livrable | **1 fichier à télécharger, 0 dépendance à installer** |
| Windows | NSIS x64 per-user, WebView2 auto |
| Linux v1 | `.deb` + AppImage |
| Linux v1.1 | Flatpak / Flathub |

---

## 2. Vision & périmètre

### Promesse
Une app de bureau qui ressemble à Spotify, mais qui lit **tes** fichiers : en local, ou sur ton Navidrome. Démarrage instantané, bibliothèque de 50 000 morceaux qui reste fluide, gapless, et aucun format refusé.

### Dans le périmètre (v1)
- Bibliothèque locale (scan récursif, tags, pochettes)
- Serveur Subsonic/Navidrome (streaming + navigation)
- File d'attente, gapless, shuffle, repeat
- Recherche instantanée (titre / artiste / album)
- Playlists locales
- Contrôles média système (MPRIS Linux, SMTC Windows) + touches multimédia
- Cache d'artwork et cache de streaming pour le hors-ligne

### Explicitement **hors** périmètre v1
> Cette liste existe pour éviter le code mort. Tout ce qui est ici ne doit **pas** apparaître dans le code avant la v2.

- Égaliseur / DSP visuel
- Crossfade
- Paroles synchronisées
- Scrobbling Last.fm
- Radio / recommandations / « mixes »
- Mobile (iOS/Android)
- Sync multi-appareils
- Thèmes custom / plugins
- Podcasts / vidéo

### Non-fonctionnel
| Critère | Cible |
|---|---|
| Démarrage à froid | < 1,5 s |
| Mémoire au repos | < 150 Mo |
| Taille de l'app (hors mpv) | < 20 Mo |
| Taille installateur (avec mpv embarqué) | 60–80 Mo |
| Dépendance à installer par l'utilisateur | **aucune** (hors WebView2 Windows, auto-installé si absent) |
| Scan 10 000 fichiers | < 30 s (parallélisé) |
| Scroll bibliothèque | 60 fps constant |
| Formats | mp3, flac, wav, ogg/vorbis, opus, aac/m4a, alac, ape, wavpack, dsf/dsd, + HTTP |
| Plateformes | Windows 10/11 x64, Linux x64 (Mint/Ubuntu/Debian, Fedora, Arch) |

---

## 3. Stack

### 3.1 Vue d'ensemble

```
┌─────────────────────────────────────────────────────┐
│  Frontend : Svelte 5 + TypeScript + Vite            │  (WebView système)
│  UI, état d'affichage, virtualisation des listes    │
└───────────────────────┬─────────────────────────────┘
                        │  invoke() / events  (IPC Tauri)
┌───────────────────────▼─────────────────────────────┐
│  Backend : Rust (Tauri 2)                           │
│  ├─ library   : scan, tags, index SQLite            │
│  ├─ providers : Local | Subsonic (trait commun)     │
│  ├─ player    : superviseur mpv + machine à états   │
│  └─ media     : MPRIS / SMTC / touches multimédia   │
└───────────────────────┬─────────────────────────────┘
                        │  JSON IPC (socket / named pipe)
┌───────────────────────▼─────────────────────────────┐
│  mpv (process séparé, sidecar)                      │
│  décodage + sortie audio + playlist gapless         │
└─────────────────────────────────────────────────────┘
```

### 3.2 Décision centrale : mpv comme moteur audio

**On n'écrit aucun décodeur audio.** `rodio`/`cpal` sont trop limités (pas de gapless, pas de réseau, formats exotiques manquants) et `symphonia` seul oblige à écrire tout le pipeline (buffering, resampling, seek). C'est exactement le mur rencontré sur l'ancien projet.

**mpv en sidecar, piloté par JSON IPC** plutôt que `libmpv` en FFI :

| Critère | mpv sidecar IPC | libmpv FFI |
|---|---|---|
| Build | trivial (aucun link) | fragile (headers, DLL, versions) |
| Isolation crash | oui (process séparé) | non (crash = app morte) |
| Mise à jour du moteur | remplacer un binaire | recompiler |
| Perf | identique (IPC négligeable) | identique |
| Contrôle | complet via propriétés/commandes | complet |

Le protocole est simple : **une commande JSON par ligne** sur un socket Unix (Linux) ou un named pipe (Windows), et des événements en retour (`property-change`, `end-file`, `file-loaded`…).

**Points clés de la config mpv :**

```ini
idle=yes
no-video=yes
force-window=no
input-default-bindings=no
input-ipc-server=<socket ou \\.\pipe\lightdio-mpv-<pid>>
gapless-audio=yes
prefetch-playlist=yes
audio-display=no
cache=yes
demuxer-max-bytes=64MiB
demuxer-readahead-secs=20
volume-max=100
```

- **Gapless & transitions** : on pousse la file dans la **playlist interne de mpv** (`playlist-append`, `playlist-next`) et on laisse mpv enchaîner. L'app ne fait que **refléter** l'état. C'est ce qui évite les blancs entre morceaux.
- **Streaming Navidrome** : on donne l'URL `stream.view` directement à mpv (`loadfile <url>`). mpv gère buffer, seek et reconnexion.
- **Égalisation de volume / ReplayGain** : `replaygain=album|track` + `replaygain-preamp`.

**Licence — décision prise :** Lightdio est publié sous **GPL-3.0-or-later**. mpv est GPL-2.0+ (« or later »), donc la combinaison est compatible et **on peut embarquer le binaire mpv** dans les installateurs. Conséquences pratiques :
- un fichier `LICENSE` (GPL-3.0) + un `docs/THIRD_PARTY_NOTICES.md` référençant mpv/FFmpeg et le lien vers leurs sources ;
- mpv tournant en **process séparé**, il y a de toute façon une séparation nette entre les deux programmes ;
- aucune restriction sur les codecs (pas de build LGPL à maintenir).

### 3.3 Détail des composants

| Couche | Choix | Pourquoi |
|---|---|---|
| Shell desktop | **Tauri 2** | binaire ~10–15 Mo, WebView système, Rust, packaging Win/Linux natif |
| Frontend | **Svelte 5** (runes) + **TypeScript** | le plus léger/rapide des frameworks UI, pas de Virtual DOM, idéal pour du scroll massif |
| Build front | **Vite** | standard, HMR instantané |
| Style | **CSS moderne natif** (variables + nesting) ou **Tailwind 4** | le design Spotify est très custom : CSS natif suffit et évite une dépendance |
| Listes | `@tanstack/svelte-virtual` | 10 000 lignes doivent rester à 60 fps |
| Icônes | `lucide-svelte` | sobre, cohérent, léger |
| Backend | **Rust 2024** (≥ 1.85) | perf, sûreté, excellent pour scan/concurrence/HTTP |
| DB | **SQLite** via `rusqlite` (`bundled`) + WAL | zéro dépendance système, `bundled` = pas de libsqlite à installer |
| FTS | **SQLite FTS5** | recherche instantanée sans service externe |
| Tags audio | `lofty` | ID3v2, FLAC, Vorbis, MP4/ALAC, APE, WAV — tout en pur Rust |
| Scan FS | `walkdir` + `rayon`/`tokio` | parcours rapide et parallélisable |
| HTTP | `reqwest` (rustls) | pas d'OpenSSL à empaqueter |
| Async runtime | `tokio` | process mgmt, sockets, timers |
| Erreurs | `thiserror` (lib) / `anyhow` (bin) | messages propres côté UI |
| Logs | `tracing` + `tracing-subscriber` | fichier rotatif dans le dossier app |
| Contrôles média | `souvlaki` | MPRIS (Linux) + SMTC (Windows) en une API |
| Touches média | `tauri-plugin-global-shortcut` | raccourcis globaux |
| Instance unique | `tauri-plugin-single-instance` | un seul player |
| Dialogs | `tauri-plugin-dialog` | sélection de dossiers |
| Hachage (auth Subsonic) | `md-5` | token = md5(password + salt) |
| Tests | `cargo test` + `vitest` | logique pure testable des deux côtés |

**Volontairement absents :** Electron, Redux/Pinia, ORM lourd, GraphQL, Electron-store, base NoSQL, framework CSS complet, librairie de composants UI. Chaque ajout doit justifier un besoin réel.

### 3.4 Arborescence cible

```
Lightdio/
├─ README.md
├─ LICENSE                      # GPL-3.0
├─ docs/
│  ├─ PLAN.md
│  ├─ CHANGELOG.md
│  └─ THIRD_PARTY_NOTICES.md
├─ package.json
├─ vite.config.ts
├─ tsconfig.json
├─ src/                          # frontend
│  ├─ app.css
│  ├─ main.ts
│  ├─ App.svelte
│  ├─ routes/
│  │  ├─ Home.svelte
│  │  ├─ Albums.svelte
│  │  ├─ AlbumDetail.svelte
│  │  ├─ Artists.svelte
│  │  ├─ ArtistDetail.svelte
│  │  ├─ Search.svelte
│  │  ├─ Playlists.svelte
│  │  └─ Settings.svelte
│  ├─ lib/
│  │  ├─ api/            # wrappers typés autour de invoke()
│  │  │  ├─ player.ts
│  │  │  ├─ library.ts
│  │  │  └─ sources.ts
│  │  ├─ state/          # stores runes (.svelte.ts)
│  │  │  ├─ player.svelte.ts
│  │  │  ├─ queue.svelte.ts
│  │  │  └─ library.svelte.ts
│  │  ├─ components/
│  │  │  ├─ layout/      # Sidebar, TopBar, MainView
│  │  │  ├─ player/      # PlayerBar, ProgressBar, VolumeControl
│  │  │  ├─ media/       # AlbumCard, TrackRow, CoverImage
│  │  │  └─ ui/          # Button, IconButton, Spinner, ContextMenu
│  │  └─ utils/
│  └─ styles/
└─ src-tauri/
   ├─ Cargo.toml
   ├─ tauri.conf.json
   ├─ binaries/                  # mpv-<target-triple> (si stratégie sidecar)
   └─ src/
      ├─ main.rs                 # bootstrap uniquement
      ├─ lib.rs                  # builder Tauri, enregistrement des commandes
      ├─ config.rs               # chemins, réglages persistés
      ├─ error.rs                # AppError (thiserror) + conversion vers l'UI
      ├─ commands/               # commandes Tauri, fines (pas de logique)
      │  ├─ mod.rs
      │  ├─ player.rs
      │  ├─ library.rs
      │  ├─ cache.rs
      │  └─ sources.rs
      ├─ player/
      │  ├─ mod.rs
      │  ├─ ipc.rs               # client JSON ligne-par-ligne
      │  ├─ supervisor.rs        # spawn / restart / shutdown de mpv
      │  ├─ state.rs             # machine à états
      │  └─ queue.rs             # file logique ↔ playlist mpv
      ├─ library/
      │  ├─ mod.rs
      │  ├─ db.rs                # schéma + migrations
      │  ├─ scan.rs              # parcours + extraction tags
      │  └─ query.rs             # requêtes de lecture + FTS
      ├─ providers/
      │  ├─ mod.rs               # trait MusicProvider
      │  ├─ local.rs
      │  └─ subsonic.rs          # client API + auth
      ├─ artwork.rs              # cache disque + resize
      ├─ stream_cache.rs         # téléchargement des morceaux distants
      └─ media.rs                # souvlaki / raccourcis
```

**Règle :** un fichier = une responsabilité. Si un fichier dépasse ~300 lignes, c'est un signal de découpage.

---

## 4. Architecture logique

### 4.1 Frontière UI / moteur

L'UI ne connaît **jamais** mpv. Elle ne parle qu'à des commandes Tauri typées. Le backend est seul à savoir que mpv existe. Ça permet un jour de changer de moteur sans toucher au frontend.

### 4.2 Machine à états du lecteur (backend)

Évite le « boolean soup » (`isPlaying && !isLoading && hasTrack`).

```
        ┌──────┐  load(queue, i)   ┌─────────┐  file-loaded  ┌─────────┐
        │ Idle │ ────────────────► │ Loading │ ────────────► │ Playing │
        └──────┘                   └─────────┘               └────┬────┘
            ▲                           │ error                  │ pause
            │ stop                      ▼                        ▼
        ┌──────┐                   ┌─────────┐  play         ┌────────┐
        │Stopped│ ◄──────────────── │ Error   │ ◄──────────── │ Paused │
        └──────┘    end-file       └─────────┘               └────────┘
```

Règles :
- Un seul état à la fois, transitions explicites, testables sans mpv (le superviseur est derrière un trait `AudioEngine` **parce qu'il y a 2 implémentations : `MpvEngine` et `FakeEngine` pour les tests**).
- `end-file` avec `reason=error` → `Error` + on saute au morceau suivant après 1 s (configurable).

### 4.3 Contrat IPC (frontend ↔ backend)

**Commandes** (noms stables, pensés pour être testés) :

```ts
// player
player_load(tracks: TrackRef[], startIndex: number, mode: 'replace'|'append'): Promise<void>
player_toggle(): Promise<void>
player_seek(ms: number): Promise<void>
player_next(): Promise<void>
player_prev(): Promise<void>
player_set_volume(v: number): Promise<void>      // 0..100
player_set_repeat(mode: 'off'|'one'|'all'): Promise<void>
player_set_shuffle(on: boolean): Promise<void>
player_stop(): Promise<void>

// library (source locale)
library_add_root(path: string): Promise<void>
library_scan(rootId?: number): Promise<ScanSummary>
library_albums(opts: { sort, offset, limit }): Promise<AlbumSummary[]>
library_album(id: string): Promise<AlbumDetail>
library_artists(): Promise<ArtistSummary[]>
library_artist(id: string): Promise<ArtistDetail>
library_search(q: string, limit: number): Promise<SearchResults>

// sources (Navidrome / Subsonic)
source_add(input: { label, url, username, password }): Promise<SourceSummary>
source_test(id: number): Promise<PingResult>
source_list(): Promise<SourceSummary[]>
source_remove(id: number): Promise<void>
```

**Événements** (backend → frontend) :

```ts
'player://state'         // { status, trackId, durationMs, volume, repeat, shuffle }
'player://position'      // { positionMs }  -> throttle 4 Hz, pas de polling
'player://track'         // { track, index, queueLength }
'player://error'         // { message, trackId? }
'library://scan'         // { phase, done, total, currentPath }
'cache://cached'         // { sourceId, trackId }  -> morceau désormais hors-ligne
```

> **Perf :** la position passe par un événement throttlé, jamais par `invoke` en boucle. 4 Hz suffit largement pour une barre de progression.

### 4.4 Modèle de données (SQLite)

```sql
-- Toutes les entités ont un id TEXT (ULID) stable, indépendant du chemin.
CREATE TABLE sources (
  id          INTEGER PRIMARY KEY,
  kind        TEXT NOT NULL CHECK (kind IN ('local','subsonic')),
  label       TEXT NOT NULL,
  base_url    TEXT,              -- subsonic
  username    TEXT,
  secret      TEXT,              -- mot de passe chiffré au repos (OS keyring) ou NULL
  root_path   TEXT,              -- local
  created_at  INTEGER NOT NULL
);

CREATE TABLE artists (
  id        TEXT PRIMARY KEY,
  source_id INTEGER NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
  name      TEXT NOT NULL,
  sort_name TEXT,
  image_url TEXT
);
CREATE UNIQUE INDEX idx_artists_src_name ON artists(source_id, name);

CREATE TABLE albums (
  id           TEXT PRIMARY KEY,
  source_id    INTEGER NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
  artist_id    TEXT REFERENCES artists(id) ON DELETE SET NULL,
  title        TEXT NOT NULL,
  year         INTEGER,
  cover_key    TEXT,             -- clé dans le cache artwork
  disc_count   INTEGER,
  track_count  INTEGER,
  duration_ms  INTEGER NOT NULL DEFAULT 0,
  added_at     INTEGER NOT NULL
);
CREATE INDEX idx_albums_artist ON albums(artist_id);

CREATE TABLE tracks (
  id           TEXT PRIMARY KEY,
  source_id    INTEGER NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
  album_id     TEXT REFERENCES albums(id) ON DELETE CASCADE,
  artist_id    TEXT REFERENCES artists(id) ON DELETE SET NULL,
  title        TEXT NOT NULL,
  disc         INTEGER NOT NULL DEFAULT 1,
  position     INTEGER NOT NULL DEFAULT 0,
  duration_ms  INTEGER NOT NULL,
  path         TEXT,             -- local
  remote_id    TEXT,             -- subsonic
  size         INTEGER,
  mtime        INTEGER,          -- détection de changement
  codec        TEXT,
  bitrate      INTEGER,
  sample_rate  INTEGER,
  bits         INTEGER,
  channels     INTEGER,
  gain_track   REAL,             -- ReplayGain
  gain_album   REAL
);
CREATE UNIQUE INDEX idx_tracks_local ON tracks(source_id, path) WHERE path IS NOT NULL;
CREATE UNIQUE INDEX idx_tracks_remote ON tracks(source_id, remote_id) WHERE remote_id IS NOT NULL;
CREATE INDEX idx_tracks_album ON tracks(album_id, disc, position);

CREATE TABLE playlists (
  id         TEXT PRIMARY KEY,
  name       TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE TABLE playlist_items (
  playlist_id TEXT NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
  track_id    TEXT NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
  position    INTEGER NOT NULL,
  PRIMARY KEY (playlist_id, position)
);

CREATE TABLE play_history (
  id        INTEGER PRIMARY KEY,
  track_id  TEXT NOT NULL,
  played_at INTEGER NOT NULL,
  ms_played INTEGER NOT NULL
);

-- Recherche instantanée
CREATE VIRTUAL TABLE tracks_fts USING fts5(
  title, artist, album, content='', tokenize='unicode61 remove_diacritics 2'
);
```

**Détection de déplacement de fichier :** au rescan, si `(size, mtime, hash_partiel)` matchent un track dont le chemin a disparu → on met à jour `path` au lieu de recréer (préserve playlists et historique).

### 4.5 Client Subsonic (Navidrome)

- Auth : `u=<user>&t=md5(password+salt)&s=<salt>&v=1.16.1&c=Lightdio&f=json`
- Endpoints v1 : `ping`, `getMusicFolders`, `getArtists`, `getArtist`, `getAlbum`, `getAlbumList2`, `search3`, `stream`, `getCoverArt`, `getPlaylists`, `getPlaylist`, `scrobble`
- **`stream` avec `format=raw`** impératif : sinon Navidrome transcode et tu perds le lossless.
- Pas de téléchargement de la bibliothèque complète : navigation à la demande (lazy) + cache local des métadonnées déjà vues.

---

## 5. Politique « zéro code mort »

Ces règles sont **contractuelles**. Elles sont la raison du redémarrage à zéro.

1. **Aucun module sans consommateur.** On n'écrit pas « au cas où ». Un fichier qui n'est importé nulle part ne rentre pas dans le repo.
2. **Pas d'abstraction avant 2 implémentations.** `MusicProvider` existe parce qu'il y a `Local` + `Subsonic`. `AudioEngine` existe parce qu'il y a `Mpv` + `Fake`. Sinon : pas de trait.
3. **`#[allow(dead_code)]` interdit.** CI en `cargo clippy -- -D warnings`.
4. **Aucun `TODO`/`FIXME` dans le code.** Soit c'est fait, soit c'est une issue GitHub, soit ça n'existe pas.
5. **Pas de code commenté, pas de dossier `old/`, `backup/`, `_v2`.** Git est là pour l'historique.
6. **Dépendance = besoin réel mesuré.** Revue des deps à chaque fin de phase (`cargo udeps`, `knip`).
7. **Chaque phase est finie ou annulée.** Pas de branche qui traîne 3 semaines.
8. **Un fichier = une responsabilité**, ~300 lignes max.

Checklist de fin de phase :

```
[ ] cargo clippy --all-targets -- -D warnings   → 0 warning
[ ] cargo test                                  → vert
[ ] tsc --noEmit                                → 0 erreur
[ ] aucune dépendance inutilisée
[ ] aucun fichier non importé (knip)
[ ] la démo de la phase fonctionne à la main
[ ] README/PLAN mis à jour si le périmètre a bougé
```

---

## 6. Plan de programmation

Découpage en **8 phases**. Chaque phase produit quelque chose de **démontrable**. On ne commence pas la suivante tant que la précédente ne passe pas sa Definition of Done.

Estimation : ~30–35 jours de travail effectif (à 4 h/j ≈ 8 semaines). Le Flatpak (v1.1) n'est pas compté.

### Phase 0 — Environnement (0,5 j)

État au 14/11/2026 sur la machine de dev (Linux Mint 22.3) :

| Outil | Version installée | Méthode |
|---|---|---|
| Rust | 1.100.0 (cargo, rustfmt, clippy) | `rustup`, profil `default` |
| Node.js | 24.22.3 LTS | archive officielle dans `~/.local/node` |
| npm | 11.19.1 | fourni avec Node |
| pnpm | 12.18.0 | `corepack` |
| mpv | à installer | script `scripts/setup-dev-system.sh` |

```bash
# Dépendances système (une seule fois, demande le mot de passe)
sudo bash scripts/setup-dev-system.sh
```

- [x] Rust, cargo, rustfmt, clippy
- [x] Node LTS + npm + pnpm
- [x] `git init` + `.gitignore`
- [x] `rustfmt.toml`, `.editorconfig`
- [ ] Dépendances système Tauri + mpv (`webkit2gtk-4.1`, `libxdo`, `mpv`…)

### Phase 1 — Squelette (1 j) — ✅ terminée

- [x] Scaffold **manuel** (pas de `create-tauri-app`) : Tauri 2.12, Svelte 5.57, Vite 7.3, TypeScript 5.9
- [x] Configuration Tauri : `com.lightdio.app`, 1180×760 (min 940×600), thème sombre
- [x] Layout : sidebar + topbar + zone principale + player bar, **sans aucune donnée factice**
- [x] `app_version()` de bout en bout (affichée en bas de la sidebar) → chaîne IPC validée
- [x] Logs via `tauri-plugin-log` (debug uniquement)
- [x] Garde-fous : `unsafe_code = "forbid"`, clippy `-D warnings`, `svelte-check` 0 erreur, TS strict
- [ ] `error.rs` + `config.rs` → reportés en phase 2 (premiers `Result`, premiers chemins)
- [ ] Barre de titre custom → reportée en phase 7 (voir note ci-dessous)

**DoD** : ✅ `pnpm tauri dev` ouvre Lightdio, layout type Spotify, version affichée.

> **Note barre de titre.** `decorations: false` + barre custom est faisable, mais sur X11 une fenêtre sans décoration
> perd le redimensionnement par les bords selon le gestionnaire de fenêtres. Reporté en phase 7 pour ne pas
> bloquer le reste ; en attendant, la barre suit le thème du système.

### Phase 2 — Moteur audio (3 j) — ✅ terminée

- [x] `player/ipc.rs` : client JSON ligne-par-ligne (lecture bufferisée, réponses par `request_id`, événements, timeouts, échec propre à la déconnexion)
- [x] `player/supervisor.rs` : résolution du binaire (sidecar → `PATH`), socket Unix / named pipe Windows, lancement mpv, observation des propriétés
- [x] `player/state.rs` : machine à états testée (6 tests unitaires)
- [x] `player/queue.rs` : file miroir de la playlist mpv (2 tests)
- [x] `commands/player.rs` : `player_state`, `player_load`, `player_toggle`, `player_seek`, `player_next`, `player_prev`, `player_set_volume`
- [x] Événements `player://state`, `player://position` (throttle 4 Hz), `player://track`
- [x] Superviseur : redémarrage auto de mpv (max 3) + restauration de la file et de la position
- [x] UI : bouton « Lire un fichier » (dialogue natif) → lecture réelle, barre de progression cliquable, volume
- [x] Test d'intégration réel avec mpv (`cargo test -- --ignored`) : chargement, `file-loaded`, position qui avance

**DoD** : ✅ lecture d'un fichier, pause/seek/next/prev, position et durée affichées, événements temps réel.

> **Trois pièges rencontrés, à garder en tête :**
> 1. `playlist-append` n'existe pas dans mpv 0.37 → utiliser `loadfile <uri> append`.
> 2. `playlist-pos` est une **propriété** : `set_property playlist-pos <n>`, pas une commande.
> 3. `loadfile` est **asynchrone** : il faut attendre que `playlist-count` reflète les ajouts avant de
>    positionner `playlist-pos`, sinon la lecture ne démarre jamais (échec silencieux).
>
> **Écart assumé vs le plan :** pas de trait `AudioEngine` + `FakeEngine`. La machine à états est pure
> (testée sans I/O) et le client IPC est testé contre un faux serveur puis contre mpv réel. Une abstraction
> n'aurait eu qu'une seule implémentation réelle — contraire à la règle « pas d'abstraction avant 2 impls ».

### Phase 3 — Bibliothèque locale (4 j) — ✅ terminée

- [x] `library/db.rs` : schéma complet + migrations versionnées (`user_version`), WAL, clés étrangères
- [x] `library/scan.rs` : `walkdir` + `lofty` + `rayon`, tags, pochette, durée, codec, repli sur l'arborescence
- [x] Scan incrémental : (taille, mtime) identiques → fichier ignoré, pas de relecture
- [x] Détection des fichiers déplacés : (taille, mtime) → l'identifiant est conservé
- [x] Suppression propre des morceaux, albums et artistes disparus
- [x] `artwork.rs` : extraction, redimensionnement 256/1000 px, cache disque dédupliqué par contenu
- [x] `library/query.rs` : albums (tri titre/artiste/récent), détail album, artistes, recherche FTS5, statistiques
- [x] `commands/library.rs` : 9 commandes, tout le bloquant en `spawn_blocking`
- [x] Progression en temps réel via `library://scan` + `library://changed`
- [x] Pochette servie en binaire (`tauri::ipc::Response`), sans protocole custom

**DoD** : ✅ dépassée sur la machine de dev (fichiers WAV de test, disque local) :

| Mesure | Cible | Réel |
|---|---|---|
| Scan 10 000 fichiers | < 30 s | **0,34 s** |
| Rescan incrémental | instantané | **0,04 s** |
| Recherche FTS | < 50 ms | **4,6 ms** |

> **Note perf :** les fichiers de test sont de petits WAV (~3 Ko, sans pochette). Avec de vrais FLAC
> et des pochettes embarquées, l'extraction d'image dominera — prévoir de re-mesurer en phase 7.

> **Deux pièges rencontrés :**
> 1. Une table FTS5 `content=''` (contentless) **n'accepte pas `DELETE`** : les triggers de
>    synchronisation échouent. On utilise donc une FTS5 classique, qui stocke sa propre copie du texte.
> 2. Les fichiers **inchangés ne sont pas reparsés** ; il faut malgré tout les marquer « vus », sinon un
>    scan sans nouveauté supprime toute la bibliothèque. Bug attrapé par le test de cycle complet.
>
> **Écart assumé :** le scanner ne dépend plus de Tauri (base + dossier + callback de progression).
> C'est ce qui permet de le tester de bout en bout sans application.

### Phase 4 — UI bibliothèque (5 j) — ✅ terminée

- [x] Connexion réelle aux stores runes (`library.svelte.ts`, `router.svelte.ts`), suppression des données factices
- [x] Grille d'albums virtualisée (colonnes calculées, `ResizeObserver`, overscan) + scroll fluide
- [x] Vue album : en-tête, pochette, liens artiste, colonnes, sélection multiple (clic / `Ctrl` / `Shift`), lecture de la sélection
- [x] Vue artistes virtualisée + artiste détail (albums de l'artiste via `library_artist_albums`)
- [x] Recherche globale : debounce 200 ms, `Ctrl+K`, artistes + albums filtrés localement, titres via FTS5
- [x] `TrackRow` : double-clic = lecture, bouton lecture au survol, menu contextuel (lire, lire ensuite, ajouter à la file)
- [x] Skeleton loaders, états vides, pochettes en `object-fit: cover` + placeholder
- [x] Cache d'artwork partagé (module) avec déduplication des requêtes en vol
- [x] DoD mesurée : 10 000 albums à 60 fps sur la machine de dev

> **Ajouts backend pour l'UI :** `library_artist_albums`, `artistId` dans `AlbumSummary`,
> `player_queue` et `player_play_next` (insertion en file sans remplacer la lecture en cours).
>
> **Reste à faire en phase 4/5 :** pagination si la bibliothèque dépasse 10 000 albums,
> sous-menu « ajouter à une playlist » (phase 7), panneau de file d'attente (phase 5).
>
> **DoD** : 10 000 albums scrollent à 60 fps. Aucune requête SQL dans le thread UI. Aucune image non cachée rechargée.

> **Mesure DoD du 17/11/2026 — atteinte.** Jeu de test : 10 000 albums, 2 000 artistes,
> 20 000 titres, 10 000 pochettes (`/tmp/lightdio-perf`), build release, fenêtre focalisée.
>
> | Scénario | Résultat |
> |---|---|
> | Repos (aucun défilement) | **61,7 fps**, p95 17 ms |
> | Défilement continu 12 000 px/s avec pochettes | **59,9 fps**, p95 19,8 ms (240 frames / 4 s) |
> | Traversée complète de la liste en 4 s (98 000 px/s, stress non réaliste) | ~48 fps |
>
> **Correction importante :** les mesures du 15/11 (26–37 fps) étaient faussées. La fenêtre
> Lightdio n'était pas au premier plan et WebKitGTK throttlait le rendu. En forçant la fenêtre
> active avant la mesure, la même grille tient 60 fps ; le code n'a pas eu besoin d'être
> réécrit. Le harness de mesure temporaire a été retiré.
>
> **Optimisations conservées :** cellules indexées par emplacement (pas de destruction/
> recréation à chaque ligne), positionnement par `translate3d`, `contain: layout paint`,
> remise à zéro de la pochette lors de la réutilisation d'une cellule.
>
> **Écart assumé :** une traversée de 10 000 albums en 4 s (8× la vitesse d'un défilement
> normal) descend à ~48 fps. Le seuil de 60 fps est tenu au-delà du défilement réaliste.

### Phase 5 — Lecteur complet (3 j) — ✅ terminée

- [x] `PlayerBar` : pochette, titre/artiste cliquables, progression draggable (optimistic UI), volume, mute
- [x] File d'attente : panneau latéral virtualisé, réordonnancement (drag), retrait, saut à un titre
- [x] Shuffle (permutation exacte, test unitaire sur 500 titres) + repeat off/one/all (mpv `loop-file`/`loop-playlist`)
- [x] MPRIS (Linux) + SMTC (Windows) via `souvlaki` — MPRIS validé de bout en bout ; SMTC à valider sous Windows (phase 8)
- [x] Touches multimédia globales (play/pause, next, prev) — validées via MPRIS/GNOME ; voir la limite X11 ci-dessous
- [x] Restauration de session : file + ordre d'origine + index + position + volume + repeat/shuffle dans `session.json`
- [x] DoD : contrôles média système opérationnels, file exacte restaurée, shuffle 500 titres sans répétition

> **Bilan du 18/11/2026 — phase 5 validée.** La validation a mis au jour plusieurs
> bugs réels, tous corrigés :
>
> 1. **MPRIS ne suivait pas mpv.** Les événements émis par mpv (pause, fin de morceau,
>    passage au suivant) ne resynchronisaient pas les contrôles système : l'état restait
>    figé. Tous les états passent maintenant par `Inner::publish_state`.
> 2. **Interblocage en fin de morceau.** `write_session` et `remove`/`move_item`/
>    `set_shuffle` prenaient les verrous `état` et `file` dans des ordres opposés.
>    Règle appliquée : ne jamais tenir les deux verrous en même temps.
> 3. **État « pause » deviné au lieu d'être lu.** `file-loaded` déduisait la pause de
>    l'état applicatif, ce qui inversait lecture et pause. mpv est désormais la source
>    de vérité (`AtomicBool` alimenté par la propriété `pause`).
> 4. **`cycle pause` refusé pendant le chargement** → on force explicitement la valeur
>    visée (`set_property pause`).
> 5. **Lecture impossible après la fin de la file** → `restart_current` relance le
>    morceau courant ; le morceau reste affiché au lieu de disparaître.
> 6. **Reprise en milieu de morceau impossible.** Le `seek` partait avant que mpv ait
>    ouvert le fichier (« error running command »). On attend `time-pos` (`wait_for_loaded`).
> 7. **`loadfile insert-next` n'existe pas dans mpv 0.37.** « Lire ensuite » échouait :
>    on ajoute en fin de playlist puis on déplace avec `playlist-move`, et la file
>    logique n'est modifiée qu'après le succès des commandes mpv.
> 8. **Les réglages démarraient mpv pour rien.** `set_volume`/`set_repeat` lançaient le
>    moteur, dont l'état `idle` effaçait le morceau courant. Ils ne touchent plus au
>    moteur s'il n'est pas lancé, et `idle-active` est ignoré pendant un chargement.
> 9. **Retard MPRIS.** Le backend `dbus` de souvlaki traite ~1 événement/seconde : à
>    4 Hz on créait une file d'attente de plusieurs minutes. On n'envoie plus que les
>    changements utiles, position comprise (toutes les 5 s).
> 10. **Ordre d'origine du shuffle** désormais persisté : le désactiver après un
>     redémarrage restaure bien l'ordre initial.
>
> **Validé de bout en bout** (jeu de test : WAV réels, file de 500 titres) :
>
> | Scénario | Résultat |
> |---|---|
> | MPRIS : nom D-Bus `org.mpris.MediaPlayer2.lightdio`, métadonnées, Play/Pause/Next/Prev/Seek/SetPosition/Volume | ✅ |
> | Reprise en milieu de morceau après redémarrage (61,9 s) | ✅ position exacte, en pause |
> | Shuffle 500 titres | ✅ 500 identifiants uniques, ordre d'origine restauré |
> | Repeat off/all/one | ✅ persisté et appliqué à mpv |
> | File : ajout alors que mpv est vide, « Lire ensuite », saut, retrait | ✅ |
> | Touches média XF86AudioPlay/Next/Prev | ✅ via MPRIS/GNOME |
>
> **Limites connues :**
> - `tauri-plugin-global-shortcut` 2.4.1 ne sait pas mapper `MediaPlayPause` sous X11
>   (« Unknown scancode »). Les touches média passent donc par MPRIS, ce qui est le
>   mécanisme standard de GNOME/KDE. Le plugin reste utile sous Windows.
> - Le réordonnancement par glisser-déposer n'a pas pu être automatisé ici (la synthèse
>   X11 ne déclenche pas le drag & drop HTML5 de WebKitGTK). La logique `move_item`
>   est couverte par un test unitaire ; une passe manuelle reste à faire.
> - SMTC Windows (`hwnd: None`) reste à brancher en phase 8.
>
> **Environnement de test persistant :** `XDG_DATA_HOME=$HOME/.cache/lightdio-perf`
> (10 000 albums, WAV réels pour les albums `a00000` à `a00007`, `session.json`).
> Lancer `./src-tauri/target/debug/lightdio` (build `tauri build --debug`) avec cette
> variable.
>
> **Dépendances ajoutées :** `souvlaki = "0.9.3"`, `tauri-plugin-global-shortcut = "2.4.1"`,
> permission `global-shortcut:default`.

### Phase 6 — Navidrome / Subsonic (4 j) — ✅ terminée

- [x] `providers/subsonic.rs` : auth salée (md5), client typé, gestion des erreurs
      (identifiants refusés, réseau, JSON invalide), tests unitaires et test réseau
      contre un faux serveur local
- [x] `source_add` / `source_test` / `source_list` / `source_remove` : la connexion est
      vérifiée (`ping`) avant l'enregistrement
- [x] Écran Réglages : ajout, test et suppression d'un serveur ; dossiers locaux et
      rescan au même endroit
- [x] Navigation : artistes → albums → titres depuis la barre latérale
      *(Subsonic renvoie l'index des artistes en une fois ; les albums restent bornés
      par artiste, donc pas de pagination nécessaire pour l'instant)*
- [x] Lecture via URL `stream.view?format=raw` (mpv pousse toute la liste de l'album,
      donc le morceau suivant est préchargé par mpv lui-même)
- [x] Cache d'artwork distant (téléchargé puis dédupliqué dans le cache disque existant)
- [x] Cache local des métadonnées distantes : albums et artistes importés dans
      `remote_albums` / `remote_artists`, puis fusionnés avec le local dans toutes les
      vues. Les morceaux d'un album restent chargés à l'ouverture (`getAlbum`).
- **DoD** : ✅ instance Navidrome 0.64.2 réelle, navigation complète, lecture d'un FLAC
  brut (`fLaC`, `audio/flac`, 12 358 748 octets, aucun transcodage), bibliothèque locale
  intacte.

> **Validation du 18/11/2026 — phase 6 terminée.** Testée sur deux serveurs :
>
> | Scénario | Résultat |
> |---|---|
> | Faux serveur Subsonic (stub local) | ajout, test, suppression, navigation, pochettes, lecture, seek ✅ |
> | **Navidrome 0.64.2 réel** | ajout, artistes → albums → titres, 17 pistes, pochettes ✅ |
> | FLAC (`sample.flac`, 12,3 Mo) | servi et lu tel quel : `Content-Type: audio/flac`, en-tête `fLaC`, `format=raw` ✅ |
> | MPRIS pendant la lecture distante | titre, artiste, durée et position ✅ |
>
> **Mot de passe :** il est maintenant stocké dans le trousseau du système
> (`keyring`, Secret Service / Credential Manager / Keychain). La base ne sert que de
> repli si le trousseau est indisponible ou verrouillé.
>
> **Dépendances ajoutées :** `reqwest` (rustls, JSON), `md-5` et `keyring`.

### Phase 7 — Finitions (5 j) — ✅ terminée

- [x] **Playlists** : création, renommage, ajout (menu contextuel « Ajouter à une
      playlist »), retrait, réordonnancement (glisser-déposer + Monter/Descendre),
      lecture, suppression. Migration SQLite v2 puis v6 (`playlist_items` accepte les
      morceaux locaux et distants) + tests unitaires. Les morceaux distants sont résolus
      au chargement de la playlist (URL de flux ou copie hors-ligne).
- [x] **Écran de premier lancement** : accueil, choix du dossier avec scan et progression,
      serveur Navidrome optionnel (ouvre les Réglages), note sur les contrôles média
      système, bouton « Passer ». Affiché uniquement si aucune source n'existe et que
      l'écran n'a pas déjà été vu (`localStorage`).
- [x] Cache de streaming (morceaux écoutés dispo hors-ligne) + badge « hors-ligne »
- [x] `play_history` + « récemment écoutés » sur l'accueil (enregistré au démarrage de
      chaque morceau, dédupliqué par titre, 8 derniers affichés)
- [x] Raccourcis clavier (espace, flèches, `Ctrl+K`, `Ctrl+→`/`Ctrl+←`)
- [x] Gestion des fichiers corrompus : erreur signalée, saut automatique au suivant
- [x] Toasts d'erreur non bloquants (empilés, refermables, auto-effacés après 8 s)
- [x] Accessibilité minimale : focus visible, `aria-label` sur les boutons icône, navigation clavier
- [x] Tests d'intégration backend sur les cas limites (dossier absent, mpv absent, DB verrouillée)
- **DoD** : aucune action ne peut planter l'app. Un fichier corrompu est sauté proprement.

> **Point d'avancement au 18/11/2026.** Playlists locales opérationnelles et testées dans
> l'UI : création, ajout de deux titres depuis le menu contextuel, réordonnancement
> (« Descendre »), retrait, lecture, renommage et suppression. La base passe en
> `user_version = 3` (`playlists`, `playlist_items`, `play_history`).
>
> L'historique d'écoute est enregistré à chaque `start-file` (canal dédié, écriture hors
> du chemin critique du lecteur) et « Récemment écoutés » s'affiche sur l'accueil.
> Raccourcis validés : espace (lecture/pause), flèches (seek ±5 s), `Ctrl+←`/`Ctrl+→`
> (précédent/suivant). Un fichier corrompu est signalé puis sauté automatiquement
> (testé avec un WAV tronqué suivi d'un fichier valide).
>
> **Premier lancement** testé sur un profil vierge : écran d'accueil, choix d'un dossier,
> scan avec progression (« 16 titres · 8 albums · 1 artiste »), puis « Commencer » vers
> la bibliothèque. Le chemin « Configurer un serveur » ouvre les Réglages et l'écran ne
> revient plus au redémarrage suivant.
>
> **Cache hors-ligne (19/11/2026).** Chaque morceau distant démarré par mpv est
> téléchargé en arrière-plan dans `streams/` (nom dérivé de la source et de l'identifiant
> distant, écriture atomique `.part`). L'URL réseau reste la référence : le lecteur lui
> substitue la copie locale quand elle existe, y compris après redémarrage et pour la
> file restaurée — si le cache est vidé, le flux reprend sans casser la file. La table
> `stream_cache` (`user_version = 4`) conserve les métadonnées des morceaux écoutés.
>
> - badge « Hors-ligne » dans les listes de titres, mis à jour en direct ;
> - section « Hors-ligne » sur l'accueil, lisible sans réseau ;
> - taille et purge du cache dans les Réglages ;
> - suppression automatique des fichiers d'un serveur retiré ;
> - quatre tests unitaires (téléchargement HTTP réel, index SQLite, purge ciblée).
>
> Limite assumée : la navigation distante (artistes → albums) reste chargée à la demande,
> donc en ligne. Le cache garantit la lecture des morceaux déjà écoutés et des métadonnées
> associées, pas le parcours complet du serveur hors connexion.
>
> **Clôture du 19/11/2026.**
>
> - Les bannières globales sont remplacées par des **toasts** empilés, refermables et
>   auto-effacés après 8 s (lecture, bibliothèque, playlists). L'erreur locale d'une
>   recherche reste inline : elle concerne l'écran courant.
> - Accessibilité : focus visible global, `aria-label` sur les champs et boutons icône,
>   `aria-current` sur la navigation active, `aria-pressed` sur les tris, `role="alert"`
>   et `aria-live` sur les toasts, fermeture au clavier via les boutons natifs.
> - Cas limites couverts par des tests : un dossier racine débranché **ne vide plus** la
>   bibliothèque (erreur propre), mpv absent est détecté par la résolution sidecar/PATH,
>   et une base verrouillée remonte « base de données verrouillée » sans panique.
> - Le bruit de tests lié aux noms de dossiers temporaires a aussi été supprimé (UUID).
>
> **Trousseau et playlists distantes (19/11/2026).** Le mot de passe des serveurs est
> placé dans le trousseau OS via `keyring` ; un repli en base est conservé si le
> trousseau est absent ou verrouillé. Les migrations reprennent automatiquement les
> anciens mots de passe. Les `playlist_items` acceptent maintenant les morceaux
> distants (`user_version = 6`) avec un instantané des métadonnées ; l'URL de flux est
> reconstruite à l'ouverture de la playlist.
>
> **Catalogue distant fusionné (19/11/2026).** Les albums et artistes des serveurs sont
> importés dans les tables `remote_albums` / `remote_artists` (`user_version = 5`) à
> l'ajout du serveur, au démarrage si nécessaire, ou via le bouton « Synchroniser ».
> Les vues Albums, Artistes, Recherche et l'accueil mélangent désormais local et distant,
> avec un badge « Local » / « Distant » sur les albums, artistes et morceaux. Le clic
> ouvre le détail au bon endroit (local ou `source-album` / `source-artist`). La recherche
> distante interroge `search3` en parallèle de la recherche FTS locale.

### Phase 8 — Packaging & distribution (5 j)

- [x] Icônes, identité visuelle (icône vectorielle + déclinaisons Tauri)
- [x] `LICENSE` (GPL-3.0) + `docs/THIRD_PARTY_NOTICES.md`, en-têtes de licence
- [x] **Embarquement de mpv** : `bundle.externalBin`, script `prepare-mpv`, sidecar résolu avant le `PATH`
- [x] **Windows** : configuration NSIS x64, `installMode: currentUser`, `webviewInstallMode: downloadBootstrapper`
- [ ] **Windows** : validation sur VM propre Win 11 **et** Win 10
- [x] **Linux** : `.deb` + `.AppImage` générés localement, `libwebkit2gtk-4.1-0` déclarée automatiquement
- [ ] **Linux** : validation sur Mint vierge
- [x] Écran `EngineMissing` (fallback mpv) + réglage manuel du chemin dans les Réglages
- [ ] `tauri-plugin-updater` : dépend d'une clé de signature et d'un endpoint de releases à fournir
- [x] CI GitHub Actions : clippy, tests, builds Linux + Windows, publication des artefacts sur tag `v*`
- [x] README utilisateur + [`CHANGELOG.md`](CHANGELOG.md)
- **DoD** : sur une VM Windows 11 vierge et une Mint vierge, on télécharge **un seul fichier**, on double-clique, on lance, on scanne un dossier et **le son sort** — sans terminal ni installation de mpv.

> **Avancement packaging du 19/11/2026.** Les installateurs Linux se construisent
> dans Ubuntu 22.04 via Docker (`make release`), pour rester compatibles avec une
> glibc 2.35 :
>
> | Fichier | Taille | Contenu vérifié |
> |---|---|---|
> | `Lightdio_0.1.0_amd64.deb` | 9,8 Mo | `usr/bin/lightdio`, `usr/bin/mpv`, icônes, `.desktop` |
> | `Lightdio_0.1.0_amd64.AppImage` | 137,7 Mo | application + sidecar, icône |
>
> Les deux binaires embarqués demandent au plus `GLIBC_2.34`.
>
> Le moteur audio est désormais configurable : chemin explicite → sidecar → `PATH`.
> Si aucun mpv n'est trouvé, un écran dédié propose de choisir le binaire sans
> bloquer la navigation une fois passé.
>
> L'AppImage est repackagée après le build avec un `AppRun` de diagnostic : si
> une bibliothèque manque ou si la glibc est trop ancienne, une boîte de dialogue
> `zenity`/`kdialog`/`xmessage` explique le problème au lieu de ne rien afficher.
>
> Les installateurs sont regroupés automatiquement avec leur empreinte SHA-256
> dans `dist/release/v<version>/` par `make release`, puis publiés en release
> GitHub (`make publish-github`) ou Gitea (`make publish-gitea`). Les binaires ne
> sont pas commités dans Git : l'AppImage dépasse les limites de nombreux serveurs
> et les releases sont le canal de téléchargement prévu.
>
> Restent les validations matérielles/VM, la signature des artefacts et la mise à
> jour automatique (clé publique + endpoint GitHub Releases).

---

## 7. Livrable & distribution

### 7.1 Ce que l'utilisateur télécharge

| Plateforme | Fichier | Poids | Expérience |
|---|---|---|---|
| **Windows 10/11 x64** | `Lightdio_x.y.z_x64-setup.exe` (NSIS) | ~65–80 Mo | double-clic → installé → icône menu Démarrer. **Aucune dépendance à installer** |
| **Linux Mint/Ubuntu/Debian** | `lightdio_x.y.z_amd64.deb` | ~45–55 Mo | double-clic → gestionnaire de paquets → installer |
| **Linux (toutes distros)** | `Lightdio_x.y.z_amd64.AppImage` | ~85–100 Mo | `chmod +x` puis double-clic |
| **Linux « store » (v1.1)** | Flatpak / Flathub | runtime partagé | `flatpak install flathub com.lightdio.app` |

Dans tous les cas : **un seul fichier à télécharger, zéro dépendance à installer à la main**. mpv est embarqué dedans.

### 7.2 « Un seul fichier qui contient tout » : jusqu'où c'est possible

C'est possible à 95 %, et il faut être clair sur les 5 % restants :

- **Windows** : un seul `.exe` d'installation contenant l'app + mpv. Reste **WebView2**, qui est un composant *du système* (comme DirectX) : présent d'office sur Windows 11 et sur la quasi-totalité des Windows 10 à jour via Edge. S'il manque, l'installateur Tauri le télécharge automatiquement (~2 Mo). Aucune action pour l'utilisateur, aucune dépendance « Lightdio ».
- **Linux** : le `.deb` et l'AppImage embarquent l'app et mpv. Le seul élément externe est **WebKitGTK**, la WebView du système (déjà présente sur Mint/Ubuntu, déclarée en dépendance du `.deb`).
- **Ce qui n'est pas faisable** : un exécutable de 15 Mo totalement autonome, sans aucune bibliothèque système. Il faudrait embarquer un moteur de navigateur complet — c'est exactement ce que fait Electron, pour 150 Mo+ et 300 Mo de RAM. Tauri + WebView système est le bon compromis.
- **Mode portable** (bonus, plus tard) : une archive ZIP qui tourne sans installation. Possible, mais WebView2 doit être présent sur la machine. À ne pas promettre en v1.

### 7.3 Windows est en fait le cas **le plus simple**

Contrairement à l'intuition :

| Point | Réalité |
|---|---|
| Formats d'installateur | **un seul** (NSIS x64) — pas de fragmentation comme sous Linux |
| WebView2 | inclus Win11, présent Win10 (Edge), sinon auto-téléchargé par l'installeur |
| Droits admin | **non requis** : installation *per-user* (`installMode: currentUser`), pas d'UAC |
| mpv | `mpv.exe` livré via `bundle.externalBin`, posé à côté de l'exe, résolu au runtime |
| Pare-feu | **aucune alerte** : l'IPC passe par un named pipe, pas par un port TCP |
| Codecs | le build mpv complet (FFmpeg) couvre tout, DSD compris |

Les deux seules vraies frictions Windows :

1. **SmartScreen** : un binaire non signé déclenche « Windows a protégé votre PC » au premier lancement. Solution : certificat de signature de code (~200–400 €/an). **Optionnel** pour un projet perso — on documente le clic « Informations complémentaires → Exécuter quand même ». À prévoir si l'app se diffuse largement.
2. **Antivirus** : même cause (binaire non signé + installeur NSIS). Même réponse.

Le vrai travail de packaging est donc **côté Linux**, pas Windows.

### 7.4 Linux : le vrai travail

| Format | Difficulté | Remarque |
|---|---|---|
| `.deb` | faible | dépendance `libwebkit2gtk-4.1-0` déclarée, réglée par apt |
| AppImage | moyenne | fichier unique, mais WebKitGTK doit exister sur le système |
| **Flatpak** | élevée | sandbox : accès aux fichiers via portails, WebKitGTK fourni par le runtime GNOME, mpv compilé dans le manifeste (précédent : Celluloid). C'est **la** voie pour l'expérience « Flathub » |

Pour le Flatpak, deux points à traiter explicitement :
- **Accès au dossier musique** : permission `--filesystem=xdg-music` (ou `home` si l'utilisateur veut scanner ailleurs), et sélecteur de dossier passant par le portail XDG.
- **mpv dans le sandbox** : on ne peut pas pointer vers un mpv de l'hôte ; il faut le fournir dans le manifeste. C'est du travail de build, pas de code applicatif.

**Cible :** `.deb` + AppImage en v1, Flatpak en v1.1 (le temps de faire le manifeste proprement).

### 7.5 Premier lancement : de la configuration, pas de l'installation

Puisque mpv et l'app sont embarqués, il n'y a **rien à installer**. La fenêtre de premier lancement sert à configurer :

1. **Choisir le dossier musique** (sélecteur natif) → scan immédiat avec barre de progression
2. **Optionnel : ajouter un serveur** (URL Navidrome, identifiant, mot de passe, bouton « Tester »)
3. **Optionnel : autoriser les contrôles média système**
4. → arrivée directe sur la bibliothèque

**Pourquoi pas d'« installateur de dépendances » au premier lancement ?** C'est une fausse bonne idée comme stratégie principale : il faut des droits admin, ça se heurte aux antivirus et aux proxys, ça casse hors ligne, et ça duplique le travail du gestionnaire de paquets. On préfère **embarquer**. 

Le seul cas où un bouton d'installation apparaît : **mpv introuvable** (build exotique, AppImage sur distro minimaliste, ou binaire supprimé). L'écran affiche alors la cause + un bouton « Installer mpv automatiquement » qui lance `winget install mpv` (Windows) ou `apt/flatpak install mpv` (Linux) via le gestionnaire du système, avec un bouton « Choisir le chemin de mpv » en secours. C'est un **fallback**, pas le chemin normal.

### 7.6 Mises à jour

- `tauri-plugin-updater` + artefacts signés, publiés en GitHub Releases.
- Vérification au démarrage, téléchargement en arrière-plan, application au redémarrage.
- **Opt-in** et désactivable dans les réglages (pas de mise à jour forcée).

### 7.7 Ce que ça change dans le code

Peu de choses, mais à faire **tôt** :

- `player/supervisor.rs` : résolution du binaire en 3 étages (sidecar → PATH → réglage) + état `EngineMissing`. *(ajouté en phase 2)*
- `tauri.conf.json` : `bundle.externalBin` (`mpv-<target-triple>`), `bundle.targets`, `installMode: currentUser`, `webviewInstallMode: downloadBootstrapper`.
- `.github/workflows/release.yml` : build Linux + Windows, signature, publication.
- Aucun changement d'architecture : le superviseur spawn déjà un process, on change juste *où* il trouve le binaire.

### 7.8 Licence

- `LICENSE` : **GPL-3.0-or-later**.
- `docs/THIRD_PARTY_NOTICES.md` : mpv (GPL-2.0+), FFmpeg (LGPL/GPL selon le build), et liens vers les sources correspondantes.
- Aucune obligation supplémentaire gênante : l'app est déjà GPL, mpv est GPL-2.0+, et les deux restent des process séparés.

---

## 8. Risques identifiés

| Risque | Impact | Mitigation |
|---|---|---|
| Parsing IPC mpv (lignes partielles, événements non sollicités) | Élevé | Client dédié avec buffer, tests sur trames réelles, logs bruts activables |
| Named pipe Windows (`\\.\pipe\...`) | Moyen | Tester tôt sur Windows, pas seulement en fin de projet |
| mpv absent (binaire supprimé, distro minimale) | Faible | Résolution en 3 étages + `EngineMissing` + bouton d'install fallback |
| Licence GPL de mpv | Faible | App déjà en GPL-3.0+ : embarquement autorisé, notices fournies |
| SmartScreen / antivirus (binaire non signé) | Moyen | Documenté au premier lancement ; signature de code si diffusion large |
| WebView2 absent (Windows 10 ancien) | Faible | `webviewInstallMode: downloadBootstrapper` dans l'installeur |
| Sandbox Flatpak (accès fichiers) | Moyen | Permissions `xdg-music` + portails ; tester le scan depuis le sandbox |
| Transcodage Navidrome qui casse le lossless | Moyen | Toujours `format=raw`, vérifier le codec reçu |
| WebKitGTK lent sur certaines configs Linux | Moyen | Fallback `WEBKIT_DISABLE_COMPOSITING_MODE=1`, profiler tôt |
| Scan long sur disque réseau/NFS | Faible | Scan incrémental + progression annulable |
| Scope creep (égaliseur, paroles, radio…) | Élevé | Liste « hors périmètre » ci-dessus, non négociable avant v2 |
| Faux positifs antivirus sur NSIS | Faible | Signature de code plus tard, sinon documenter |

---

## 9. Conventions

- **Rust** : `rustfmt` par défaut, noms explicites, pas de `unwrap()` hors tests/binaire, erreurs typées (`thiserror`) remontées en `Result<T, AppError>`.
- **TypeScript** : `strict: true`, pas de `any`, types générés/mirrorés à la main depuis les structs Rust (un seul fichier `src/lib/api/types.ts` = source de vérité côté front).
- **Svelte** : runes uniquement (`$state`, `$derived`, `$effect`), pas de stores legacy.
- **Commits** : conventionnels (`feat:`, `fix:`, `refactor:`, `chore:`) et un commit = un changement cohérent.
- **Branches** : `phase/2-audio-engine`, supprimée après merge.
- **Nommage** : `snake_case` en Rust, `camelCase` en TS, `PascalCase` pour les composants Svelte.

---

## 10. Prochaine action

1. ~~Valider le nom~~ → **Lightdio**, ~~trancher la licence~~ → **GPL-3.0-or-later + mpv embarqué**.
2. ~~Phase 0~~ ✅, ~~phase 1~~ ✅, ~~phase 2~~ ✅, ~~phase 3 (bibliothèque locale)~~ ✅,
   ~~phase 4 (UI bibliothèque)~~ ✅, ~~phase 5 (lecteur complet)~~ ✅,
   ~~phase 6 (Navidrome / Subsonic)~~ ✅, ~~phase 7 (finitions)~~ ✅.
3. **Phase 8 (Packaging & distribution)** : icônes, licence/notices, mpv embarqué,
   installateurs Windows/Linux, écran `EngineMissing`, mises à jour et CI.
4. Jeu de test persistant : `$HOME/.cache/lightdio-perf` (10 000 albums + WAV réels),
   régénérable avec `make corpus`.
5. Garder en tête le critère final : *un seul fichier téléchargé, un double-clic, le son sort*.
