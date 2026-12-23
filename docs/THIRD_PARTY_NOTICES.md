# Third-party notices

Lightdio est distribué sous **GPL-3.0-or-later**. Il embarque ou utilise les
composants tiers suivants.

## mpv

- Projet : <https://mpv.io/>
- Dépôt : <https://github.com/mpv-player/mpv>
- Licence : **GPL-2.0-or-later**
- Utilisation : moteur de décodage et de lecture audio, lancé comme processus
  séparé et piloté par IPC JSON.

Le binaire mpv embarqué dans les installateurs est distribué avec sa propre
licence et ses propres sources. Les sources correspondantes sont disponibles
sur le dépôt officiel ci-dessus.

## FFmpeg

- Projet : <https://ffmpeg.org/>
- Dépôt : <https://git.ffmpeg.org/ffmpeg.git>
- Licence : **LGPL-2.1-or-later** ou **GPL-2.0-or-later** selon les codecs
  activés dans le build mpv utilisé.
- Utilisation : décodage des formats audio via mpv.

Le build mpv officiel embarque FFmpeg. Les sources de FFmpeg et les options de
compilation du binaire distribué sont celles du build mpv correspondant.

## Bibliothèques utilisées

Lightdio utilise notamment :

- Tauri 2 — Apache-2.0 / MIT — <https://tauri.app/>
- Svelte — MIT — <https://svelte.dev/>
- SQLite / rusqlite — domaine public / MIT — <https://sqlite.org/>
- lofty — MIT / Apache-2.0 — <https://github.com/Serial-ATA/lofty-rs>
- keyring-rs — MIT / Apache-2.0 — <https://github.com/open-source-cooperative/keyring-rs>
- reqwest — MIT / Apache-2.0 — <https://github.com/seanmonstar/reqwest>
- souvlaki — MIT — <https://github.com/SinjoDefer/souvlaki>

Les licences complètes de ces composants sont disponibles dans leurs dépôts
respectifs et dans les métadonnées Cargo/npm du projet.
