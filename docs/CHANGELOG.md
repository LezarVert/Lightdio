# Notes de version

## 0.1.0 — en préparation

Première version publique de Lightdio.

### Bibliothèque

- Scan local incrémental avec extraction des tags et pochettes.
- Serveurs Navidrome / Subsonic : catalogue d'albums et d'artistes importé localement.
- Vues Albums, Artistes et Recherche fusionnant les morceaux locaux et distants.
- Badges de source Local / Distant.
- Recherche FTS locale et recherche distante `search3`.

### Lecture

- Moteur mpv embarqué, piloté en JSON IPC, avec gapless.
- File d'attente, shuffle, repeat, restauration de session.
- Contrôles média système MPRIS (Linux) et SMTC (Windows).
- Lecture d'un album complet depuis sa pochette.
- Cache hors-ligne des morceaux distants écoutés.
- Lecture locale ou en cache automatiquement selon disponibilité.

### Organisation

- Playlists locales et mixtes (morceaux locaux et distants).
- Historique d'écoute et « Récemment écoutés ».
- Écran de premier lancement.
- Vue « Aléatoire » : albums et morceaux tirés au hasard (local + distant),
  playlist melting-pot immédiate et sections par genre.
- Les genres des fichiers locaux sont lus dans les tags ; une analyse
  supplémentaire est proposée depuis la vue Aléatoire après mise à jour.

### Sécurité et finitions

- Mots de passe des serveurs dans le trousseau du système.
- Écran de secours si mpv est introuvable, avec choix manuel du binaire.
- Paquets Linux construits pour Ubuntu 22.04+ (`GLIBC_2.34` maximum).
- `make release` unique : image Docker et caches réutilisés, tous les
  installateurs de la plateforme générés et regroupés automatiquement.
- AppImage avec diagnostic de démarrage : une boîte de dialogue signale les
  bibliothèques manquantes ou une distribution trop ancienne.
- Toasts d'erreur, raccourcis clavier et accessibilité de base.
- Mises en page Windows/Linux, icônes et notices tierces.

### Limites connues

- Les playlists distantes sont stockées dans Lightdio, pas synchronisées vers Navidrome.
- La navigation complète d'un serveur reste en ligne ; seuls les morceaux écoutés sont hors-ligne.
- Les mises à jour automatiques ne sont pas encore signées/publication configurée.
