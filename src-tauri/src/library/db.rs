//! Ouverture de la base et migrations.

use std::path::Path;

use rusqlite::Connection;

use crate::error::AppError;

pub fn open(path: &Path) -> Result<Connection, AppError> {
    let connection = Connection::open(path)?;
    connection.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA foreign_keys = ON;
         PRAGMA synchronous = NORMAL;
         PRAGMA busy_timeout = 5000;",
    )?;
    migrate(&connection)?;
    Ok(connection)
}

pub(crate) fn migrate(connection: &Connection) -> Result<(), AppError> {
    let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;

    if version < 1 {
        connection.execute_batch(SCHEMA_V1)?;
        connection.pragma_update(None, "user_version", 1)?;
    }

    if version < 2 {
        connection.execute_batch(SCHEMA_V2)?;
        connection.pragma_update(None, "user_version", 2)?;
    }

    if version < 3 {
        connection.execute_batch(SCHEMA_V3)?;
        connection.pragma_update(None, "user_version", 3)?;
    }

    if version < 4 {
        connection.execute_batch(SCHEMA_V4)?;
        connection.pragma_update(None, "user_version", 4)?;
    }

    if version < 5 {
        connection.execute_batch(SCHEMA_V5)?;
        connection.pragma_update(None, "user_version", 5)?;
    }

    if version < 6 {
        connection.execute_batch(SCHEMA_V6)?;
        connection.pragma_update(None, "user_version", 6)?;
    }

    if version < 7 {
        connection.execute_batch(SCHEMA_V7)?;
        connection.pragma_update(None, "user_version", 7)?;
    }

    Ok(())
}

const SCHEMA_V1: &str = r#"
CREATE TABLE sources (
    id         INTEGER PRIMARY KEY,
    kind       TEXT NOT NULL CHECK (kind IN ('local', 'subsonic')),
    label      TEXT NOT NULL,
    base_url   TEXT,
    username   TEXT,
    secret     TEXT,
    root_path  TEXT,
    created_at INTEGER NOT NULL
);

CREATE TABLE artists (
    id         TEXT PRIMARY KEY,
    source_id  INTEGER NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    name       TEXT NOT NULL,
    sort_name  TEXT,
    image_key  TEXT,
    UNIQUE (source_id, name)
);

CREATE TABLE albums (
    id          TEXT PRIMARY KEY,
    source_id   INTEGER NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    artist_id   TEXT REFERENCES artists(id) ON DELETE SET NULL,
    folder      TEXT NOT NULL,
    title       TEXT NOT NULL,
    year        INTEGER,
    cover_key   TEXT,
    disc_count  INTEGER NOT NULL DEFAULT 1,
    track_count INTEGER NOT NULL DEFAULT 0,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    added_at    INTEGER NOT NULL,
    UNIQUE (source_id, folder)
);

CREATE TABLE tracks (
    id          TEXT PRIMARY KEY,
    source_id   INTEGER NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    album_id    TEXT REFERENCES albums(id) ON DELETE CASCADE,
    artist_id   TEXT REFERENCES artists(id) ON DELETE SET NULL,
    title       TEXT NOT NULL,
    disc        INTEGER NOT NULL DEFAULT 1,
    position    INTEGER NOT NULL DEFAULT 0,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    path        TEXT NOT NULL,
    size        INTEGER NOT NULL DEFAULT 0,
    mtime       INTEGER NOT NULL DEFAULT 0,
    codec       TEXT,
    bitrate     INTEGER,
    sample_rate INTEGER,
    bits        INTEGER,
    channels    INTEGER,
    UNIQUE (source_id, path)
);

CREATE INDEX idx_tracks_album ON tracks(album_id, disc, position);

-- FTS « classique » (pas contentless) : DELETE fonctionne, ce qui permet
-- aux triggers de rester simples.
CREATE VIRTUAL TABLE tracks_fts USING fts5(
    title,
    artist,
    album,
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER tracks_ai AFTER INSERT ON tracks BEGIN
    INSERT INTO tracks_fts (rowid, title, artist, album)
    VALUES (
        new.rowid,
        new.title,
        COALESCE((SELECT name FROM artists WHERE id = new.artist_id), ''),
        COALESCE((SELECT title FROM albums WHERE id = new.album_id), '')
    );
END;

CREATE TRIGGER tracks_au AFTER UPDATE ON tracks BEGIN
    DELETE FROM tracks_fts WHERE rowid = old.rowid;
    INSERT INTO tracks_fts (rowid, title, artist, album)
    VALUES (
        new.rowid,
        new.title,
        COALESCE((SELECT name FROM artists WHERE id = new.artist_id), ''),
        COALESCE((SELECT title FROM albums WHERE id = new.album_id), '')
    );
END;

CREATE TRIGGER tracks_ad AFTER DELETE ON tracks BEGIN
    DELETE FROM tracks_fts WHERE rowid = old.rowid;
END;
"#;

const SCHEMA_V2: &str = r#"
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

CREATE INDEX idx_playlist_items_track ON playlist_items(track_id);
"#;

const SCHEMA_V3: &str = r#"
CREATE TABLE play_history (
    id        INTEGER PRIMARY KEY,
    track_id  TEXT NOT NULL,
    played_at INTEGER NOT NULL,
    ms_played INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX idx_play_history_track ON play_history(track_id, played_at);
"#;

const SCHEMA_V4: &str = r#"
CREATE TABLE stream_cache (
    source_id   INTEGER NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    track_id    TEXT NOT NULL,
    title       TEXT NOT NULL,
    artist      TEXT,
    album       TEXT,
    album_id    TEXT,
    artist_id   TEXT,
    cover_key   TEXT,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    size        INTEGER NOT NULL DEFAULT 0,
    cached_at   INTEGER NOT NULL,
    PRIMARY KEY (source_id, track_id)
);

CREATE INDEX idx_stream_cache_recent ON stream_cache(cached_at DESC);
"#;

const SCHEMA_V5: &str = r#"
CREATE TABLE remote_artists (
    source_id   INTEGER NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    id          TEXT NOT NULL,
    name        TEXT NOT NULL,
    album_count INTEGER NOT NULL DEFAULT 0,
    cover_key   TEXT,
    PRIMARY KEY (source_id, id)
);

CREATE INDEX idx_remote_artists_name ON remote_artists(name COLLATE NOCASE);

CREATE TABLE remote_albums (
    source_id   INTEGER NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    id          TEXT NOT NULL,
    name        TEXT NOT NULL,
    artist_id   TEXT,
    artist_name TEXT,
    year        INTEGER,
    cover_key   TEXT,
    song_count  INTEGER NOT NULL DEFAULT 0,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    added_at    INTEGER NOT NULL,
    PRIMARY KEY (source_id, id)
);

CREATE INDEX idx_remote_albums_name ON remote_albums(name COLLATE NOCASE);
CREATE INDEX idx_remote_albums_artist ON remote_albums(source_id, artist_id);
"#;

const SCHEMA_V6: &str = r#"
DROP INDEX IF EXISTS idx_playlist_items_track;

ALTER TABLE playlist_items RENAME TO playlist_items_old;

CREATE TABLE playlist_items (
    playlist_id TEXT NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
    position    INTEGER NOT NULL,
    track_id    TEXT REFERENCES tracks(id) ON DELETE CASCADE,
    source_id   INTEGER REFERENCES sources(id) ON DELETE CASCADE,
    remote_id   TEXT,
    title       TEXT NOT NULL,
    artist      TEXT,
    album       TEXT,
    album_id    TEXT,
    artist_id   TEXT,
    cover_key   TEXT,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    disc        INTEGER NOT NULL DEFAULT 0,
    track_no    INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (playlist_id, position),
    CHECK (track_id IS NOT NULL OR (source_id IS NOT NULL AND remote_id IS NOT NULL))
);

INSERT INTO playlist_items (
    playlist_id, position, track_id, title, duration_ms, disc, track_no
)
SELECT pi.playlist_id, pi.position, pi.track_id,
       COALESCE(t.title, ''), COALESCE(t.duration_ms, 0),
       COALESCE(t.disc, 0), COALESCE(t.position, 0)
FROM playlist_items_old pi
LEFT JOIN tracks t ON t.id = pi.track_id;

DROP TABLE playlist_items_old;

CREATE INDEX idx_playlist_items_track ON playlist_items(track_id);
CREATE INDEX idx_playlist_items_remote ON playlist_items(source_id, remote_id);
"#;

const SCHEMA_V7: &str = r#"
ALTER TABLE tracks ADD COLUMN genre TEXT;
-- Permet de reparcourir une seule fois les fichiers déjà indexés quand
-- l'extraction des tags évolue (les fichiers inchangés sont normalement ignorés).
ALTER TABLE tracks ADD COLUMN metadata_version INTEGER NOT NULL DEFAULT 0;
ALTER TABLE albums ADD COLUMN genre TEXT;
ALTER TABLE remote_albums ADD COLUMN genre TEXT;
-- Force une resynchronisation du catalogue distant après l'ajout des genres.
ALTER TABLE sources ADD COLUMN catalog_version INTEGER NOT NULL DEFAULT 0;

CREATE INDEX idx_tracks_genre ON tracks(genre COLLATE NOCASE);
CREATE INDEX idx_albums_genre ON albums(genre COLLATE NOCASE);
CREATE INDEX idx_remote_albums_genre ON remote_albums(genre COLLATE NOCASE);
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_idempotente() {
        let directory = std::env::temp_dir().join(format!("lightdio-db-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("test.sqlite3");

        {
            let connection = open(&path).unwrap();
            let version: i64 = connection
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .unwrap();
            assert_eq!(version, 7);
        }

        // Réouverture : aucune migration supplémentaire, aucune erreur.
        {
            let connection = open(&path).unwrap();
            let version: i64 = connection
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .unwrap();
            assert_eq!(version, 7);
        }

        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn migre_les_playlists_locales_sans_perdre_les_titres() {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(SCHEMA_V1).unwrap();
        connection.execute_batch(SCHEMA_V2).unwrap();
        connection.execute_batch(SCHEMA_V3).unwrap();
        connection.execute_batch(SCHEMA_V4).unwrap();
        connection.execute_batch(SCHEMA_V5).unwrap();
        connection.pragma_update(None, "user_version", 5).unwrap();

        connection
            .execute_batch(
                "INSERT INTO sources (id, kind, label, root_path, created_at)
                     VALUES (1, 'local', 'Test', '/musique', 0);
                 INSERT INTO artists (id, source_id, name) VALUES ('ar1', 1, 'Artiste');
                 INSERT INTO albums (id, source_id, artist_id, folder, title, added_at)
                     VALUES ('al1', 1, 'ar1', 'dossier', 'Album', 0);
                 INSERT INTO tracks (id, source_id, album_id, artist_id, title,
                     duration_ms, path)
                     VALUES ('t1', 1, 'al1', 'ar1', 'Titre', 1234, '/musique/t1.wav');
                 INSERT INTO playlists (id, name, created_at, updated_at)
                     VALUES ('p1', 'Playlist', 0, 0);
                 INSERT INTO playlist_items (playlist_id, track_id, position)
                     VALUES ('p1', 't1', 0);",
            )
            .unwrap();

        migrate(&connection).unwrap();

        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 7);

        let (track_id, title, duration): (Option<String>, String, i64) = connection
            .query_row(
                "SELECT track_id, title, duration_ms FROM playlist_items
                 WHERE playlist_id = 'p1'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(track_id.as_deref(), Some("t1"));
        assert_eq!(title, "Titre");
        assert_eq!(duration, 1234);
    }
}
