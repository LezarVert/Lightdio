//! Lectures de la bibliothèque (albums, artistes, morceaux, recherche).

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumSummary {
    pub id: String,
    pub title: String,
    pub artist: Option<String>,
    pub artist_id: Option<String>,
    pub year: Option<u32>,
    pub cover_key: Option<String>,
    pub track_count: u32,
    pub duration_ms: u64,
    /// Source distante, `None` pour un album local.
    pub source_id: Option<i64>,
    pub remote: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistSummary {
    pub id: String,
    pub name: String,
    pub album_count: u32,
    pub track_count: u32,
    /// Source distante, `None` pour un artiste local.
    pub source_id: Option<i64>,
    pub remote: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackSummary {
    pub id: String,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_id: Option<String>,
    pub artist_id: Option<String>,
    pub cover_key: Option<String>,
    pub disc: u32,
    pub position: u32,
    pub duration_ms: u64,
    /// Chemin absolu, directement lisible par mpv.
    pub uri: String,
    /// Source distante d'origine (`None` pour la bibliothèque locale).
    pub source_id: Option<i64>,
    /// Identifiant du morceau chez le serveur distant.
    pub remote_id: Option<String>,
    /// Le morceau vient d'un serveur distant.
    pub remote: bool,
    /// Le morceau est présent dans le cache de streaming.
    pub cached: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumDetail {
    pub album: AlbumSummary,
    pub tracks: Vec<TrackSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryStats {
    pub albums: u32,
    pub artists: u32,
    pub tracks: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GenreSummary {
    pub name: String,
    pub track_count: u32,
    pub album_count: u32,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AlbumSort {
    Title,
    Artist,
    Recent,
}

pub fn albums(
    connection: &Connection,
    sort: AlbumSort,
    offset: u32,
    limit: u32,
) -> Result<Vec<AlbumSummary>, AppError> {
    let order = match sort {
        AlbumSort::Title => "title COLLATE NOCASE",
        AlbumSort::Artist => "artist COLLATE NOCASE, year",
        AlbumSort::Recent => "added_at DESC, title COLLATE NOCASE",
    };

    let sql = format!(
        "SELECT id, title, artist, artist_id, year, cover_key, track_count, duration_ms,
                source_id, remote
         FROM (
             SELECT a.id AS id, a.title AS title, ar.name AS artist, a.artist_id AS artist_id,
                    a.year AS year, a.cover_key AS cover_key, a.track_count AS track_count,
                    a.duration_ms AS duration_ms, NULL AS source_id, 0 AS remote,
                    a.added_at AS added_at
             FROM albums a
             LEFT JOIN artists ar ON ar.id = a.artist_id

             UNION ALL

             SELECT ra.id, ra.name, ra.artist_name, ra.artist_id, ra.year, ra.cover_key,
                    ra.song_count, ra.duration_ms, ra.source_id, 1, ra.added_at
             FROM remote_albums ra
         )
         ORDER BY {order}
         LIMIT ?1 OFFSET ?2"
    );

    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map([limit, offset], album_from_row)?;

    let mut albums = Vec::new();
    for row in rows {
        albums.push(row?);
    }
    Ok(albums)
}

/// Albums tirés au hasard dans le catalogue fusionné (local + distant).
pub fn random_albums(
    connection: &Connection,
    limit: u32,
    genre: Option<&str>,
) -> Result<Vec<AlbumSummary>, AppError> {
    let mut statement = connection.prepare(
        "SELECT id, title, artist, artist_id, year, cover_key, track_count, duration_ms,
                source_id, remote
         FROM (
             SELECT a.id AS id, a.title AS title, ar.name AS artist,
                    a.artist_id AS artist_id, a.year AS year, a.cover_key AS cover_key,
                    a.track_count AS track_count, a.duration_ms AS duration_ms,
                    NULL AS source_id, 0 AS remote, a.genre AS genre
             FROM albums a
             LEFT JOIN artists ar ON ar.id = a.artist_id

             UNION ALL

             SELECT ra.id, ra.name, ra.artist_name, ra.artist_id, ra.year, ra.cover_key,
                    ra.song_count, ra.duration_ms, ra.source_id, 1, ra.genre
             FROM remote_albums ra
         )
         WHERE (?1 IS NULL OR genre = ?1 COLLATE NOCASE)
         ORDER BY RANDOM()
         LIMIT ?2",
    )?;

    let rows = statement.query_map(rusqlite::params![genre, limit], album_from_row)?;
    let mut albums = Vec::new();
    for row in rows {
        albums.push(row?);
    }
    Ok(albums)
}

/// Morceaux locaux tirés au hasard, éventuellement filtrés par genre.
pub fn random_tracks(
    connection: &Connection,
    limit: u32,
    genre: Option<&str>,
) -> Result<Vec<TrackSummary>, AppError> {
    let mut statement = connection.prepare(
        "SELECT t.id, t.title, ar.name, al.title, al.id, al.cover_key, ar.id,
                t.disc, t.position, t.duration_ms, t.path
         FROM tracks t
         LEFT JOIN artists ar ON ar.id = t.artist_id
         LEFT JOIN albums al ON al.id = t.album_id
         WHERE (?1 IS NULL OR t.genre = ?1 COLLATE NOCASE)
         ORDER BY RANDOM()
         LIMIT ?2",
    )?;

    let rows = statement.query_map(rusqlite::params![genre, limit], track_from_row)?;
    let mut tracks = Vec::new();
    for row in rows {
        tracks.push(row?);
    }
    Ok(tracks)
}

/// Genres connus, du plus représenté au moins représenté.
pub fn genres(connection: &Connection) -> Result<Vec<GenreSummary>, AppError> {
    let mut statement = connection.prepare(
        "SELECT MIN(genre) AS name,
                SUM(track_count) AS track_count,
                SUM(album_count) AS album_count
         FROM (
             SELECT genre, COUNT(*) AS track_count, 0 AS album_count
             FROM tracks
             WHERE genre IS NOT NULL AND TRIM(genre) <> ''
             GROUP BY genre COLLATE NOCASE

             UNION ALL

             SELECT genre, 0, COUNT(*)
             FROM albums
             WHERE genre IS NOT NULL AND TRIM(genre) <> ''
             GROUP BY genre COLLATE NOCASE

             UNION ALL

             SELECT genre, COALESCE(SUM(song_count), 0), COUNT(*)
             FROM remote_albums
             WHERE genre IS NOT NULL AND TRIM(genre) <> ''
             GROUP BY genre COLLATE NOCASE
         )
         GROUP BY genre COLLATE NOCASE
         ORDER BY track_count DESC, name COLLATE NOCASE",
    )?;

    let rows = statement.query_map([], |row| {
        Ok(GenreSummary {
            name: row.get(0)?,
            track_count: row.get::<_, i64>(1)? as u32,
            album_count: row.get::<_, i64>(2)? as u32,
        })
    })?;

    let mut genres = Vec::new();
    for row in rows {
        genres.push(row?);
    }
    Ok(genres)
}

pub fn album(connection: &Connection, id: &str) -> Result<Option<AlbumDetail>, AppError> {
    let album = connection
        .query_row(
            "SELECT a.id, a.title, ar.name, ar.id, a.year, a.cover_key, a.track_count,
                    a.duration_ms, NULL, 0
             FROM albums a
             LEFT JOIN artists ar ON ar.id = a.artist_id
             WHERE a.id = ?1",
            [id],
            album_from_row,
        )
        .ok();

    let Some(album) = album else {
        return Ok(None);
    };

    let mut statement = connection.prepare(
        "SELECT t.id, t.title, ar.name, al.title, al.id, al.cover_key, ar.id,
                t.disc, t.position, t.duration_ms, t.path
         FROM tracks t
         LEFT JOIN artists ar ON ar.id = t.artist_id
         LEFT JOIN albums al ON al.id = t.album_id
         WHERE t.album_id = ?1
         ORDER BY t.disc, t.position, t.title COLLATE NOCASE",
    )?;

    let rows = statement.query_map([id], track_from_row)?;
    let mut tracks = Vec::new();
    for row in rows {
        tracks.push(row?);
    }

    Ok(Some(AlbumDetail { album, tracks }))
}

pub fn albums_by_artist(
    connection: &Connection,
    artist_id: &str,
) -> Result<Vec<AlbumSummary>, AppError> {
    let mut statement = connection.prepare(
        "SELECT a.id, a.title, ar.name, ar.id, a.year, a.cover_key, a.track_count,
                a.duration_ms, NULL, 0
         FROM albums a
         LEFT JOIN artists ar ON ar.id = a.artist_id
         WHERE a.artist_id = ?1
         ORDER BY a.year, a.title COLLATE NOCASE",
    )?;

    let rows = statement.query_map([artist_id], album_from_row)?;
    let mut albums = Vec::new();
    for row in rows {
        albums.push(row?);
    }
    Ok(albums)
}

pub fn artists(connection: &Connection) -> Result<Vec<ArtistSummary>, AppError> {
    let mut statement = connection.prepare(
        "SELECT id, name, album_count, track_count, source_id, remote
         FROM (
             SELECT ar.id AS id, ar.name AS name,
                    (SELECT COUNT(*) FROM albums al WHERE al.artist_id = ar.id) AS album_count,
                    (SELECT COUNT(*) FROM tracks t WHERE t.artist_id = ar.id) AS track_count,
                    NULL AS source_id, 0 AS remote
             FROM artists ar

             UNION ALL

             SELECT ra.id, ra.name, ra.album_count, 0, ra.source_id, 1
             FROM remote_artists ra
         )
         ORDER BY name COLLATE NOCASE",
    )?;

    let rows = statement.query_map([], |row| {
        Ok(ArtistSummary {
            id: row.get(0)?,
            name: row.get(1)?,
            album_count: row.get::<_, i64>(2)? as u32,
            track_count: row.get::<_, i64>(3)? as u32,
            source_id: row.get(4)?,
            remote: row.get::<_, i64>(5)? != 0,
        })
    })?;

    let mut artists = Vec::new();
    for row in rows {
        artists.push(row?);
    }
    Ok(artists)
}

pub fn artists_by_source(
    connection: &Connection,
    source_id: i64,
) -> Result<Vec<ArtistSummary>, AppError> {
    let mut statement = connection.prepare(
        "SELECT ar.id, ar.name,
                (SELECT COUNT(*) FROM albums al WHERE al.artist_id = ar.id),
                (SELECT COUNT(*) FROM tracks t WHERE t.artist_id = ar.id)
         FROM artists ar
         WHERE ar.source_id = ?1
         ORDER BY ar.name COLLATE NOCASE",
    )?;

    let rows = statement.query_map([source_id], |row| {
        Ok(ArtistSummary {
            id: row.get(0)?,
            name: row.get(1)?,
            album_count: row.get::<_, i64>(2)? as u32,
            track_count: row.get::<_, i64>(3)? as u32,
            source_id: None,
            remote: false,
        })
    })?;

    let mut artists = Vec::new();
    for row in rows {
        artists.push(row?);
    }
    Ok(artists)
}

pub fn search_tracks(
    connection: &Connection,
    query: &str,
    limit: u32,
) -> Result<Vec<TrackSummary>, AppError> {
    let term = to_match_expression(query);
    if term.is_empty() {
        return Ok(Vec::new());
    }

    let mut statement = connection.prepare(
        "SELECT t.id, t.title, ar.name, al.title, al.id, al.cover_key, ar.id,
                t.disc, t.position, t.duration_ms, t.path
         FROM tracks_fts
         JOIN tracks t ON t.rowid = tracks_fts.rowid
         LEFT JOIN artists ar ON ar.id = t.artist_id
         LEFT JOIN albums al ON al.id = t.album_id
         WHERE tracks_fts MATCH ?1
         ORDER BY rank
         LIMIT ?2",
    )?;

    let rows = statement.query_map([term, limit.to_string()], track_from_row)?;
    let mut tracks = Vec::new();
    for row in rows {
        tracks.push(row?);
    }
    Ok(tracks)
}

pub fn recent_tracks(connection: &Connection, limit: u32) -> Result<Vec<TrackSummary>, AppError> {
    let mut statement = connection.prepare(
        "SELECT t.id, t.title, ar.name, al.title, al.id, al.cover_key, ar.id,
                t.disc, t.position, t.duration_ms, t.path
         FROM (
             SELECT track_id, MAX(played_at) AS last_played
             FROM play_history
             GROUP BY track_id
         ) h
         JOIN tracks t ON t.id = h.track_id
         LEFT JOIN artists ar ON ar.id = t.artist_id
         LEFT JOIN albums al ON al.id = t.album_id
         ORDER BY h.last_played DESC
         LIMIT ?1",
    )?;

    let rows = statement.query_map([limit], track_from_row)?;
    let mut tracks = Vec::new();
    for row in rows {
        tracks.push(row?);
    }
    Ok(tracks)
}

pub fn stats(connection: &Connection) -> Result<LibraryStats, AppError> {
    let (albums, artists, tracks) = connection.query_row(
        "SELECT
             (SELECT COUNT(*) FROM albums) + (SELECT COUNT(*) FROM remote_albums),
             (SELECT COUNT(*) FROM artists) + (SELECT COUNT(*) FROM remote_artists),
             (SELECT COUNT(*) FROM tracks)
                 + (SELECT COALESCE(SUM(song_count), 0) FROM remote_albums)",
        [],
        |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
            ))
        },
    )?;

    Ok(LibraryStats {
        albums: albums as u32,
        artists: artists as u32,
        tracks: tracks as u32,
    })
}

fn album_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<AlbumSummary> {
    Ok(AlbumSummary {
        id: row.get(0)?,
        title: row.get(1)?,
        artist: row.get(2)?,
        artist_id: row.get(3)?,
        year: row.get::<_, Option<i64>>(4)?.map(|year| year as u32),
        cover_key: row.get(5)?,
        track_count: row.get::<_, i64>(6)? as u32,
        duration_ms: row.get::<_, i64>(7)? as u64,
        source_id: row.get(8)?,
        remote: row.get::<_, i64>(9)? != 0,
    })
}

pub(crate) fn track_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<TrackSummary> {
    Ok(TrackSummary {
        id: row.get(0)?,
        title: row.get(1)?,
        artist: row.get(2)?,
        album: row.get(3)?,
        album_id: row.get(4)?,
        cover_key: row.get(5)?,
        artist_id: row.get(6)?,
        disc: row.get::<_, i64>(7)? as u32,
        position: row.get::<_, i64>(8)? as u32,
        duration_ms: row.get::<_, i64>(9)? as u64,
        uri: row.get(10)?,
        source_id: None,
        remote_id: None,
        remote: false,
        cached: false,
    })
}

/// Transforme une saisie utilisateur en expression FTS5 sûre (préfixes par mot).
fn to_match_expression(query: &str) -> String {
    query
        .split_whitespace()
        .map(|word| word.replace(['"', '*'], ""))
        .filter(|word| !word.is_empty())
        .map(|word| format!("\"{word}\"*"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use rusqlite::{Connection, params};

    use super::*;
    use crate::library::db;

    #[test]
    fn expression_fts_neutralise_les_caracteres_speciaux() {
        assert_eq!(to_match_expression("déjà vu"), "\"déjà\"* \"vu\"*");
        assert_eq!(to_match_expression("a\"b*"), "\"ab\"*");
        assert_eq!(to_match_expression("   "), "");
        assert_eq!(to_match_expression("***"), "");
    }

    #[test]
    fn les_recents_sont_ordonnes_et_dedupliques() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch("PRAGMA foreign_keys = ON;")
            .unwrap();
        db::migrate(&connection).unwrap();

        connection
            .execute(
                "INSERT INTO sources (id, kind, label, root_path, created_at)
                 VALUES (1, 'local', 'Test', '/tmp', 0)",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO artists (id, source_id, name) VALUES ('ar1', 1, 'Artiste')",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO albums (id, source_id, artist_id, folder, title, added_at)
                 VALUES ('al1', 1, 'ar1', 'album', 'Album', 0)",
                [],
            )
            .unwrap();

        for (id, title) in [("t1", "Un"), ("t2", "Deux")] {
            connection
                .execute(
                    "INSERT INTO tracks (id, source_id, album_id, artist_id, title,
                        duration_ms, path)
                     VALUES (?1, 1, 'al1', 'ar1', ?2, 1000, ?3)",
                    params![id, title, format!("/tmp/{id}.wav")],
                )
                .unwrap();
        }

        connection
            .execute_batch(
                "INSERT INTO play_history (track_id, played_at, ms_played) VALUES
                    ('t1', 10, 0), ('t2', 20, 0), ('t1', 30, 0);",
            )
            .unwrap();

        let recent = recent_tracks(&connection, 10).unwrap();
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0].id, "t1");
        assert_eq!(recent[1].id, "t2");
    }

    #[test]
    fn tire_des_albums_et_titres_par_genre() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch("PRAGMA foreign_keys = ON;")
            .unwrap();
        db::migrate(&connection).unwrap();

        connection
            .execute(
                "INSERT INTO sources (id, kind, label, root_path, created_at)
                 VALUES (1, 'local', 'Test', '/tmp', 0)",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO artists (id, source_id, name) VALUES ('ar1', 1, 'Artiste')",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO albums (id, source_id, artist_id, folder, title, genre, added_at)
                 VALUES ('al1', 1, 'ar1', 'rock', 'Rock', 'Rock', 0),
                        ('al2', 1, 'ar1', 'jazz', 'Jazz', 'Jazz', 0)",
                [],
            )
            .unwrap();

        for (id, album, genre) in [
            ("t1", "al1", "Rock"),
            ("t2", "al1", "Rock"),
            ("t3", "al2", "Jazz"),
        ] {
            connection
                .execute(
                    "INSERT INTO tracks (id, source_id, album_id, artist_id, title,
                        duration_ms, path, genre, metadata_version)
                     VALUES (?1, 1, ?2, 'ar1', ?1, 1000, ?3, ?4, 1)",
                    params![id, album, format!("/tmp/{id}.wav"), genre],
                )
                .unwrap();
        }

        let rock = random_tracks(&connection, 10, Some("Rock")).unwrap();
        assert_eq!(rock.len(), 2);
        assert!(
            rock.iter()
                .all(|track| track.album_id.as_deref() == Some("al1"))
        );

        let albums = random_albums(&connection, 10, Some("Rock")).unwrap();
        assert_eq!(albums.len(), 1);
        assert_eq!(albums[0].title, "Rock");

        let genres = genres(&connection).unwrap();
        assert_eq!(genres.len(), 2);
        assert_eq!(genres[0].name, "Rock");
        assert_eq!(genres[0].track_count, 2);
        assert_eq!(genres[1].name, "Jazz");
    }
}
