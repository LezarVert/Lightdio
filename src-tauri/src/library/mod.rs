//! Bibliothèque locale : base SQLite, scan et lectures.

pub mod db;
pub mod offline;
pub mod playlists;
pub mod query;
pub mod remote_catalog;
pub mod scan;

pub use offline::CacheStats;
pub use playlists::{PlaylistDetail, PlaylistSummary, PlaylistTrackInput};
pub use query::{
    AlbumDetail, AlbumSort, AlbumSummary, ArtistSummary, GenreSummary, LibraryStats, TrackSummary,
};
pub use remote_catalog::CatalogSummary;
/// Source locale (une racine de scan) telle que stockée en base.
#[derive(Debug, Clone)]
pub struct SourceRow {
    pub id: i64,
    pub root_path: String,
}

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use rusqlite::{Connection, params};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::artwork;
use crate::config::Paths;
use crate::error::AppError;
use crate::providers::subsonic::{RemoteAlbum, SubsonicClient};
use crate::secrets::SecretStore;
use crate::stream_cache::StreamCache;

#[derive(Clone)]
pub struct Library {
    pub(crate) inner: Arc<Inner>,
}

pub(crate) struct Inner {
    pub(crate) connection: Mutex<Connection>,
    pub(crate) app: AppHandle,
    pub(crate) artwork_dir: PathBuf,
    pub(crate) cache: StreamCache,
    pub(crate) secrets: SecretStore,
    pub(crate) scanning: AtomicBool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceSummary {
    pub id: i64,
    pub kind: String,
    pub label: String,
    pub root_path: Option<String>,
    pub base_url: Option<String>,
    pub username: Option<String>,
}

/// Identifiants d'un serveur Subsonic, lus en base.
#[derive(Debug, Clone)]
pub struct SubsonicSource {
    pub id: i64,
    pub base_url: String,
    pub username: String,
    pub secret: String,
}

impl Library {
    pub fn open(app: &AppHandle, paths: &Paths) -> Result<Self, AppError> {
        let connection = db::open(&paths.database)?;
        let cache = StreamCache::new(paths.streams.clone())?;

        Ok(Self {
            inner: Arc::new(Inner {
                connection: Mutex::new(connection),
                app: app.clone(),
                artwork_dir: paths.artwork.clone(),
                cache,
                secrets: SecretStore,
                scanning: AtomicBool::new(false),
            }),
        })
    }

    pub fn stream_cache(&self) -> StreamCache {
        self.inner.cache.clone()
    }

    pub(crate) fn connection(&self) -> Result<MutexGuard<'_, Connection>, AppError> {
        self.inner
            .connection
            .lock()
            .map_err(|_| AppError::Invalid("base de données verrouillée".to_string()))
    }

    pub fn add_root(&self, path: &str) -> Result<SourceRow, AppError> {
        let root = PathBuf::from(path);
        if !root.is_dir() {
            return Err(AppError::Invalid(format!("dossier introuvable : {path}")));
        }

        let label = root
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string());

        let connection = self.connection()?;

        let existing: Option<i64> = connection
            .query_row(
                "SELECT id FROM sources WHERE kind = 'local' AND root_path = ?1",
                [path],
                |row| row.get(0),
            )
            .ok();

        let id = match existing {
            Some(id) => id,
            None => {
                connection.execute(
                    "INSERT INTO sources (kind, label, root_path, created_at)
                     VALUES ('local', ?1, ?2, ?3)",
                    params![label, path, now()],
                )?;
                connection.last_insert_rowid()
            }
        };

        Ok(SourceRow {
            id,
            root_path: path.to_string(),
        })
    }

    pub fn sources(&self) -> Result<Vec<SourceSummary>, AppError> {
        let connection = self.connection()?;
        let mut statement = connection.prepare(
            "SELECT id, kind, label, root_path, base_url, username
             FROM sources ORDER BY kind, label COLLATE NOCASE",
        )?;

        let rows = statement.query_map([], |row| {
            Ok(SourceSummary {
                id: row.get(0)?,
                kind: row.get(1)?,
                label: row.get(2)?,
                root_path: row.get(3)?,
                base_url: row.get(4)?,
                username: row.get(5)?,
            })
        })?;

        let mut sources = Vec::new();
        for row in rows {
            sources.push(row?);
        }
        Ok(sources)
    }

    /// Ajoute un serveur Navidrome / Subsonic. Le mot de passe est stocké dans
    /// la base (le keyring système arrivera avec le packaging, phase 8).
    pub fn add_subsonic(
        &self,
        label: &str,
        base_url: &str,
        username: &str,
        secret: &str,
    ) -> Result<i64, AppError> {
        let label = label.trim();
        let label = if label.is_empty() {
            base_url
                .split("://")
                .nth(1)
                .and_then(|rest| rest.split('/').next())
                .unwrap_or(base_url)
                .to_string()
        } else {
            label.to_string()
        };

        let id = {
            let connection = self.connection()?;
            connection.execute(
                "INSERT INTO sources (kind, label, base_url, username, secret, created_at)
                 VALUES ('subsonic', ?1, ?2, ?3, ?4, ?5)",
                params![
                    label,
                    base_url.trim().trim_end_matches('/'),
                    username.trim(),
                    secret,
                    now()
                ],
            )?;
            connection.last_insert_rowid()
        };

        match self.inner.secrets.store(id, secret) {
            Ok(()) => {
                if let Err(error) = self.clear_db_secret(id) {
                    log::warn!(
                        "mot de passe stocké dans le trousseau mais base non nettoyée : {error}"
                    );
                }
            }
            Err(error) => {
                log::warn!("trousseau indisponible, mot de passe conservé dans la base : {error}");
            }
        }

        Ok(id)
    }

    pub fn remove_source(&self, id: i64) -> Result<(), AppError> {
        {
            let connection = self.connection()?;
            connection.execute("DELETE FROM sources WHERE id = ?1", [id])?;
        }
        if let Err(error) = self.inner.secrets.delete(id) {
            log::warn!("suppression du mot de passe dans le trousseau : {error}");
        }
        self.inner.cache.clear_source(id)?;
        Ok(())
    }

    pub fn subsonic_source(&self, id: i64) -> Result<SubsonicSource, AppError> {
        let row = {
            let connection = self.connection()?;
            connection
                .query_row(
                    "SELECT base_url, username, secret
                     FROM sources
                     WHERE id = ?1 AND kind = 'subsonic'",
                    [id],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, Option<String>>(2)?,
                        ))
                    },
                )
                .map_err(|_| AppError::Invalid("serveur Subsonic introuvable".to_string()))?
        };

        Ok(SubsonicSource {
            id,
            base_url: row.0,
            username: row.1,
            secret: self.resolve_secret(id, row.2),
        })
    }

    /// Sources distantes dont le catalogue n'a jamais été importé.
    pub fn sources_without_catalog(&self) -> Result<Vec<SubsonicSource>, AppError> {
        let rows = {
            let connection = self.connection()?;
            let mut statement = connection.prepare(
                "SELECT s.id, s.base_url, s.username, s.secret
                 FROM sources s
                 WHERE s.kind = 'subsonic'
                   AND (
                       s.catalog_version < 1
                       OR NOT EXISTS (SELECT 1 FROM remote_albums ra WHERE ra.source_id = s.id)
                   )
                 ORDER BY s.label COLLATE NOCASE",
            )?;

            let mapped = statement.query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            })?;

            let mut rows = Vec::new();
            for row in mapped {
                rows.push(row?);
            }
            rows
        };

        Ok(self.sources_with_secrets(rows))
    }

    pub fn subsonic_sources(&self) -> Result<Vec<SubsonicSource>, AppError> {
        let rows = {
            let connection = self.connection()?;
            let mut statement = connection.prepare(
                "SELECT id, base_url, username, secret
                 FROM sources
                 WHERE kind = 'subsonic'
                 ORDER BY label COLLATE NOCASE",
            )?;

            let mapped = statement.query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            })?;

            let mut rows = Vec::new();
            for row in mapped {
                rows.push(row?);
            }
            rows
        };

        Ok(self.sources_with_secrets(rows))
    }

    fn sources_with_secrets(
        &self,
        rows: Vec<(i64, String, String, Option<String>)>,
    ) -> Vec<SubsonicSource> {
        rows.into_iter()
            .map(|(id, base_url, username, stored)| SubsonicSource {
                id,
                base_url,
                username,
                secret: self.resolve_secret(id, stored),
            })
            .collect()
    }

    /// Lit le trousseau ; migre au passage un ancien mot de passe resté en base.
    fn resolve_secret(&self, source_id: i64, stored: Option<String>) -> String {
        match self.inner.secrets.load(source_id) {
            Ok(Some(secret)) => secret,
            Ok(None) => match stored {
                Some(secret) => {
                    match self.inner.secrets.store(source_id, &secret) {
                        Ok(()) => {
                            if let Err(error) = self.clear_db_secret(source_id) {
                                log::warn!("nettoyage du mot de passe en base : {error}");
                            }
                        }
                        Err(error) => {
                            log::warn!("trousseau indisponible, repli sur la base : {error}");
                        }
                    }
                    secret
                }
                None => String::new(),
            },
            Err(error) => {
                log::warn!("lecture du trousseau impossible, repli sur la base : {error}");
                stored.unwrap_or_default()
            }
        }
    }

    fn clear_db_secret(&self, source_id: i64) -> Result<(), AppError> {
        let connection = self.connection()?;
        connection.execute(
            "UPDATE sources SET secret = NULL WHERE id = ?1",
            [source_id],
        )?;
        Ok(())
    }

    /// Migre les mots de passe encore présents en base vers le trousseau.
    pub fn migrate_secrets(&self) {
        let rows = {
            let Ok(connection) = self.connection() else {
                return;
            };
            let Ok(mut statement) =
                connection.prepare("SELECT id, secret FROM sources WHERE secret IS NOT NULL")
            else {
                return;
            };
            let Ok(mapped) = statement.query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            }) else {
                return;
            };
            mapped.filter_map(Result::ok).collect::<Vec<_>>()
        };

        for (id, secret) in rows {
            match self.inner.secrets.store(id, &secret) {
                Ok(()) => {
                    if let Err(error) = self.clear_db_secret(id) {
                        log::warn!("mot de passe migré mais base non nettoyée : {error}");
                    }
                }
                Err(error) => {
                    log::warn!("migration du mot de passe impossible (source {id}) : {error}");
                }
            }
        }
    }

    pub fn replace_remote_catalog(
        &self,
        source_id: i64,
        albums: &[RemoteAlbum],
    ) -> Result<CatalogSummary, AppError> {
        let connection = self.connection()?;
        remote_catalog::replace(&connection, source_id, albums)
    }

    pub fn local_sources(&self, source_id: Option<i64>) -> Result<Vec<SourceRow>, AppError> {
        let connection = self.connection()?;
        let mut statement = connection.prepare(
            "SELECT id, root_path FROM sources
             WHERE kind = 'local' AND root_path IS NOT NULL AND (?1 IS NULL OR id = ?1)",
        )?;

        let rows = statement.query_map([source_id], |row| {
            Ok(SourceRow {
                id: row.get(0)?,
                root_path: row.get(1)?,
            })
        })?;

        let mut sources = Vec::new();
        for row in rows {
            sources.push(row?);
        }
        Ok(sources)
    }

    /// Signale à l'interface que les vues doivent être rechargées.
    pub fn notify_changed(&self) {
        let _ = self
            .inner
            .app
            .emit("library://changed", serde_json::json!({}));
    }

    /// Démarre un scan en arrière-plan ; la progression passe par `library://scan`.
    pub fn start_scan(&self, source_id: Option<i64>) -> Result<(), AppError> {
        if self.inner.scanning.swap(true, Ordering::SeqCst) {
            return Err(AppError::Invalid("un scan est déjà en cours".to_string()));
        }

        let library = self.clone();

        std::thread::spawn(move || {
            let result = (|| -> Result<scan::ScanSummary, AppError> {
                let sources = library.local_sources(source_id)?;
                if sources.is_empty() {
                    return Err(AppError::Invalid("aucune source locale".to_string()));
                }

                let on_progress = |progress: scan::ScanProgress| {
                    if let Err(error) = library.inner.app.emit("library://scan", progress) {
                        log::debug!("émission library://scan impossible : {error}");
                    }
                };

                let scanner = scan::Scanner {
                    connection: &library.inner.connection,
                    artwork_dir: &library.inner.artwork_dir,
                    on_progress: &on_progress,
                };

                scanner.scan(&sources)
            })();

            library.inner.scanning.store(false, Ordering::SeqCst);

            match result {
                Ok(summary) => {
                    log::info!(
                        "scan terminé : {} fichiers, {} ajoutés, {} mis à jour, {} supprimés",
                        summary.total,
                        summary.added,
                        summary.updated,
                        summary.removed
                    );
                    let _ = library.inner.app.emit("library://changed", &summary);
                }
                Err(error) => {
                    log::error!("scan : {error}");
                    let _ = library
                        .inner
                        .app
                        .emit("library://scan-error", error.to_string());
                }
            }
        });

        Ok(())
    }

    pub fn albums(
        &self,
        sort: AlbumSort,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<AlbumSummary>, AppError> {
        let connection = self.connection()?;
        query::albums(&connection, sort, offset, limit.clamp(1, 10_000))
    }

    pub fn random_albums(
        &self,
        limit: u32,
        genre: Option<&str>,
    ) -> Result<Vec<AlbumSummary>, AppError> {
        let connection = self.connection()?;
        query::random_albums(&connection, limit.clamp(1, 100), genre)
    }

    pub fn random_tracks(
        &self,
        limit: u32,
        genre: Option<&str>,
    ) -> Result<Vec<TrackSummary>, AppError> {
        let connection = self.connection()?;
        query::random_tracks(&connection, limit.clamp(1, 200), genre)
    }

    pub fn genres(&self) -> Result<Vec<GenreSummary>, AppError> {
        let connection = self.connection()?;
        query::genres(&connection)
    }

    pub fn album(&self, id: &str) -> Result<Option<AlbumDetail>, AppError> {
        let connection = self.connection()?;
        query::album(&connection, id)
    }

    pub fn albums_by_artist(&self, artist_id: &str) -> Result<Vec<AlbumSummary>, AppError> {
        let connection = self.connection()?;
        query::albums_by_artist(&connection, artist_id)
    }

    pub fn artists(&self) -> Result<Vec<ArtistSummary>, AppError> {
        let connection = self.connection()?;
        query::artists(&connection)
    }

    pub fn artists_by_source(&self, source_id: i64) -> Result<Vec<ArtistSummary>, AppError> {
        let connection = self.connection()?;
        query::artists_by_source(&connection, source_id)
    }

    pub fn search(&self, term: &str, limit: u32) -> Result<Vec<TrackSummary>, AppError> {
        let connection = self.connection()?;
        query::search_tracks(&connection, term, limit.clamp(1, 200))
    }

    pub fn recent_tracks(&self, limit: u32) -> Result<Vec<TrackSummary>, AppError> {
        let connection = self.connection()?;
        query::recent_tracks(&connection, limit.clamp(1, 100))
    }

    pub fn record_play(&self, track_id: &str) -> Result<(), AppError> {
        let connection = self.connection()?;
        connection.execute(
            "INSERT INTO play_history (track_id, played_at, ms_played) VALUES (?1, ?2, 0)",
            params![track_id, now()],
        )?;
        Ok(())
    }

    pub fn stats(&self) -> Result<LibraryStats, AppError> {
        let connection = self.connection()?;
        query::stats(&connection)
    }

    pub fn is_cached(&self, source_id: i64, track_id: &str) -> bool {
        self.inner.cache.is_cached(source_id, track_id)
    }

    pub fn record_cached(&self, entry: &offline::CacheEntry) -> Result<(), AppError> {
        let connection = self.connection()?;
        offline::record(&connection, entry)
    }

    pub fn offline_tracks(&self, limit: u32) -> Result<Vec<TrackSummary>, AppError> {
        let connection = self.connection()?;
        offline::tracks(&connection, &self.inner.cache, limit.clamp(1, 1_000))
    }

    pub fn cache_stats(&self) -> Result<CacheStats, AppError> {
        let connection = self.connection()?;
        offline::stats(&connection)
    }

    pub fn cache_clear(&self) -> Result<(), AppError> {
        {
            let connection = self.connection()?;
            offline::clear(&connection)?;
        }
        self.inner.cache.clear()
    }

    pub fn playlists(&self) -> Result<Vec<PlaylistSummary>, AppError> {
        let connection = self.connection()?;
        playlists::list(&connection)
    }

    pub fn playlist_create(&self, name: &str) -> Result<PlaylistSummary, AppError> {
        let connection = self.connection()?;
        playlists::create(&connection, name)
    }

    pub fn playlist_rename(&self, id: &str, name: &str) -> Result<(), AppError> {
        let connection = self.connection()?;
        playlists::rename(&connection, id, name)
    }

    pub fn playlist_delete(&self, id: &str) -> Result<(), AppError> {
        let connection = self.connection()?;
        playlists::delete(&connection, id)
    }

    pub fn playlist_detail(&self, id: &str) -> Result<PlaylistDetail, AppError> {
        let mut detail = {
            let connection = self.connection()?;
            playlists::detail(&connection, id)?
        };
        self.hydrate_playlist(&mut detail);
        Ok(detail)
    }

    pub fn playlist_add_tracks(
        &self,
        id: &str,
        tracks: &[PlaylistTrackInput],
    ) -> Result<PlaylistDetail, AppError> {
        let mut detail = {
            let connection = self.connection()?;
            playlists::add_tracks(&connection, id, tracks)?
        };
        self.hydrate_playlist(&mut detail);
        Ok(detail)
    }

    pub fn playlist_remove(&self, id: &str, index: u32) -> Result<PlaylistDetail, AppError> {
        let mut detail = {
            let connection = self.connection()?;
            playlists::remove(&connection, id, index)?
        };
        self.hydrate_playlist(&mut detail);
        Ok(detail)
    }

    pub fn playlist_move(&self, id: &str, from: u32, to: u32) -> Result<PlaylistDetail, AppError> {
        let mut detail = {
            let connection = self.connection()?;
            playlists::move_item(&connection, id, from, to)?
        };
        self.hydrate_playlist(&mut detail);
        Ok(detail)
    }

    /// Complète les morceaux distants d'une playlist : URL de flux et cache.
    fn hydrate_playlist(&self, detail: &mut PlaylistDetail) {
        let mut clients: HashMap<i64, Option<SubsonicClient>> = HashMap::new();

        for track in &mut detail.tracks {
            let Some(source_id) = track.source_id else {
                continue;
            };
            let Some(remote_id) = track.remote_id.clone() else {
                continue;
            };

            track.cached = self.inner.cache.is_cached(source_id, &remote_id);

            let client =
                clients
                    .entry(source_id)
                    .or_insert_with(|| match self.subsonic_source(source_id) {
                        Ok(source) => {
                            SubsonicClient::new(&source.base_url, &source.username, &source.secret)
                                .ok()
                        }
                        Err(error) => {
                            log::warn!("source distante {source_id} indisponible : {error}");
                            None
                        }
                    });

            if let Some(client) = client {
                track.uri = client.stream_url(&remote_id);
            } else if let Some(uri) = self.inner.cache.local_uri(source_id, &remote_id) {
                track.uri = uri;
            }
        }
    }

    pub fn artwork(&self, album_id: &str, size: u32) -> Result<Vec<u8>, AppError> {
        let key: Option<String> = {
            let connection = self.connection()?;
            connection
                .query_row(
                    "SELECT cover_key FROM albums WHERE id = ?1",
                    [album_id],
                    |row| row.get(0),
                )
                .map_err(|_| AppError::Invalid("album inconnu".to_string()))?
        };

        let key =
            key.ok_or_else(|| AppError::Invalid("cet album n'a pas de pochette".to_string()))?;

        artwork::read(&self.inner.artwork_dir, &key, size)
            .ok_or_else(|| AppError::Invalid("pochette introuvable".to_string()))
    }

    /// Télécharge une pochette distante, la fait passer par le cache disque
    /// (dédupliqué par contenu) puis renvoie la taille demandée.
    pub async fn remote_artwork(
        &self,
        source_id: i64,
        cover_id: &str,
        size: u32,
    ) -> Result<Vec<u8>, AppError> {
        let size = if size >= artwork::FULL {
            artwork::FULL
        } else {
            artwork::GRID
        };

        let library = self.clone();
        let source =
            tauri::async_runtime::spawn_blocking(move || library.subsonic_source(source_id))
                .await
                .map_err(|error| AppError::Invalid(format!("tâche interrompue : {error}")))??;
        let client = SubsonicClient::new(&source.base_url, &source.username, &source.secret)?;
        let bytes = client.cover_art(cover_id, size).await?;

        let directory = self.inner.artwork_dir.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let key = artwork::store(&directory, &bytes)
                .ok_or_else(|| AppError::Invalid("pochette distante illisible".to_string()))?;
            artwork::read(&directory, &key, size)
                .ok_or_else(|| AppError::Invalid("pochette distante introuvable".to_string()))
        })
        .await
        .map_err(|error| AppError::Invalid(format!("tâche interrompue : {error}")))?
    }
}

pub(crate) fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}
