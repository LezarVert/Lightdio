//! Index SQLite du cache de streaming : métadonnées des morceaux distants
//! conservés pour une écoute hors-ligne.

use rusqlite::{Connection, params};
use serde::Serialize;

use super::query::TrackSummary;
use crate::error::AppError;
use crate::stream_cache::StreamCache;

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheStats {
    pub tracks: u32,
    pub bytes: u64,
}

/// Métadonnées enregistrées avec le fichier téléchargé.
pub struct CacheEntry {
    pub source_id: i64,
    pub track_id: String,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_id: Option<String>,
    pub artist_id: Option<String>,
    pub cover_key: Option<String>,
    pub duration_ms: u64,
    pub size: u64,
}

pub fn record(connection: &Connection, entry: &CacheEntry) -> Result<(), AppError> {
    connection.execute(
        "INSERT INTO stream_cache (
             source_id, track_id, title, artist, album, album_id, artist_id,
             cover_key, duration_ms, size, cached_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT(source_id, track_id) DO UPDATE SET
             title = excluded.title,
             artist = excluded.artist,
             album = excluded.album,
             album_id = excluded.album_id,
             artist_id = excluded.artist_id,
             cover_key = excluded.cover_key,
             duration_ms = excluded.duration_ms,
             size = excluded.size,
             cached_at = excluded.cached_at",
        params![
            entry.source_id,
            entry.track_id,
            entry.title,
            entry.artist,
            entry.album,
            entry.album_id,
            entry.artist_id,
            entry.cover_key,
            entry.duration_ms as i64,
            entry.size as i64,
            super::now(),
        ],
    )?;
    Ok(())
}

/// Morceaux du cache, du plus récemment écouté au plus ancien. Les fichiers
/// disparus sont ignorés (le cache peut être vidé à la main).
pub fn tracks(
    connection: &Connection,
    cache: &StreamCache,
    limit: u32,
) -> Result<Vec<TrackSummary>, AppError> {
    let mut statement = connection.prepare(
        "SELECT source_id, track_id, title, artist, album, album_id,
                artist_id, cover_key, duration_ms
         FROM stream_cache
         ORDER BY cached_at DESC, rowid DESC
         LIMIT ?1",
    )?;

    let rows = statement.query_map([limit], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, Option<String>>(3)?,
            row.get::<_, Option<String>>(4)?,
            row.get::<_, Option<String>>(5)?,
            row.get::<_, Option<String>>(6)?,
            row.get::<_, Option<String>>(7)?,
            row.get::<_, i64>(8)? as u64,
        ))
    })?;

    let mut tracks = Vec::new();
    for row in rows {
        let (
            source_id,
            track_id,
            title,
            artist,
            album,
            album_id,
            artist_id,
            cover_key,
            duration_ms,
        ) = row?;
        let Some(uri) = cache.local_uri(source_id, &track_id) else {
            continue;
        };

        tracks.push(TrackSummary {
            id: track_id.clone(),
            title,
            artist,
            album,
            album_id,
            artist_id,
            cover_key,
            disc: 0,
            position: 0,
            duration_ms,
            uri,
            source_id: Some(source_id),
            remote_id: Some(track_id),
            remote: true,
            cached: true,
        });
    }
    Ok(tracks)
}

pub fn stats(connection: &Connection) -> Result<CacheStats, AppError> {
    let (tracks, bytes) = connection.query_row(
        "SELECT COUNT(*), COALESCE(SUM(size), 0) FROM stream_cache",
        [],
        |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
    )?;

    Ok(CacheStats {
        tracks: tracks as u32,
        bytes: bytes.max(0) as u64,
    })
}

pub fn clear(connection: &Connection) -> Result<(), AppError> {
    connection.execute("DELETE FROM stream_cache", [])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::db;
    use rusqlite::Connection;

    fn database() -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        db::migrate(&connection).unwrap();
        connection
            .execute(
                "INSERT INTO sources (id, kind, label, root_path, created_at)
                 VALUES (1, 'local', 'Test', '/musique', 0)",
                [],
            )
            .unwrap();
        connection
    }

    fn entry(track_id: &str) -> CacheEntry {
        CacheEntry {
            source_id: 1,
            track_id: track_id.to_string(),
            title: format!("Titre {track_id}"),
            artist: Some("Artiste".to_string()),
            album: Some("Album".to_string()),
            album_id: Some("al1".to_string()),
            artist_id: Some("ar1".to_string()),
            cover_key: None,
            duration_ms: 60_000,
            size: 12,
        }
    }

    #[test]
    fn enregistre_liste_et_vide_l_index() {
        let directory = std::env::temp_dir().join(format!(
            "lightdio-offline-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        let cache = StreamCache::new(directory.clone()).unwrap();
        let connection = database();

        record(&connection, &entry("so1")).unwrap();
        record(&connection, &entry("so2")).unwrap();
        std::fs::write(cache.path(1, "so1"), b"audio").unwrap();
        std::fs::write(cache.path(1, "so2"), b"audio").unwrap();

        let listed = tracks(&connection, &cache, 20).unwrap();
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].id, "so2", "le plus récent d'abord");
        assert!(listed[0].cached);

        let totals = stats(&connection).unwrap();
        assert_eq!(totals.tracks, 2);
        assert_eq!(totals.bytes, 24);

        // Un fichier manquant n'apparaît pas dans la liste.
        std::fs::remove_file(cache.path(1, "so1")).unwrap();
        assert_eq!(tracks(&connection, &cache, 20).unwrap().len(), 1);

        clear(&connection).unwrap();
        assert_eq!(stats(&connection).unwrap().tracks, 0);

        let _ = std::fs::remove_dir_all(directory);
    }
}
