//! Playlists : morceaux locaux et distants, création, édition et ordre.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::now;
use super::query::TrackSummary;
use crate::error::AppError;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistSummary {
    pub id: String,
    pub name: String,
    pub track_count: u32,
    pub duration_ms: u64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistDetail {
    pub playlist: PlaylistSummary,
    pub tracks: Vec<TrackSummary>,
}

/// Morceau envoyé par l'interface pour être ajouté à une playlist.
///
/// Les champs sont recopiés du `TrackSummary` : `uri`, `remote` et `cached`
/// sont ignorés par Serde. Un morceau distant est identifié par
/// `sourceId` + `remoteId` ; un morceau local par `id`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistTrackInput {
    pub id: String,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_id: Option<String>,
    pub artist_id: Option<String>,
    pub cover_key: Option<String>,
    pub duration_ms: u64,
    pub disc: u32,
    pub position: u32,
    pub source_id: Option<i64>,
    pub remote_id: Option<String>,
}

struct Item {
    track_id: Option<String>,
    source_id: Option<i64>,
    remote_id: Option<String>,
    title: String,
    artist: Option<String>,
    album: Option<String>,
    album_id: Option<String>,
    artist_id: Option<String>,
    cover_key: Option<String>,
    duration_ms: i64,
    disc: i64,
    track_no: i64,
}

pub fn list(connection: &Connection) -> Result<Vec<PlaylistSummary>, AppError> {
    let mut statement = connection.prepare(
        "SELECT p.id, p.name,
            (SELECT COUNT(*) FROM playlist_items pi WHERE pi.playlist_id = p.id),
            COALESCE((
                SELECT SUM(CASE WHEN t.id IS NOT NULL THEN t.duration_ms ELSE pi.duration_ms END)
                FROM playlist_items pi LEFT JOIN tracks t ON t.id = pi.track_id
                WHERE pi.playlist_id = p.id
            ), 0),
            p.updated_at
         FROM playlists p
         ORDER BY p.name COLLATE NOCASE",
    )?;

    let rows = statement.query_map([], |row| {
        Ok(PlaylistSummary {
            id: row.get(0)?,
            name: row.get(1)?,
            track_count: row.get::<_, i64>(2)? as u32,
            duration_ms: row.get::<_, i64>(3)? as u64,
            updated_at: row.get(4)?,
        })
    })?;

    let mut playlists = Vec::new();
    for row in rows {
        playlists.push(row?);
    }
    Ok(playlists)
}

pub fn create(connection: &Connection, name: &str) -> Result<PlaylistSummary, AppError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::Invalid("nom de playlist vide".to_string()));
    }

    let id = Uuid::new_v4().to_string();
    let updated_at = now();
    connection.execute(
        "INSERT INTO playlists (id, name, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)",
        params![id, name, updated_at],
    )?;

    Ok(PlaylistSummary {
        id,
        name: name.to_string(),
        track_count: 0,
        duration_ms: 0,
        updated_at,
    })
}

pub fn rename(connection: &Connection, id: &str, name: &str) -> Result<(), AppError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::Invalid("nom de playlist vide".to_string()));
    }

    let changed = connection.execute(
        "UPDATE playlists SET name = ?2, updated_at = ?3 WHERE id = ?1",
        params![id, name, now()],
    )?;
    if changed == 0 {
        return Err(AppError::Invalid("playlist introuvable".to_string()));
    }
    Ok(())
}

pub fn delete(connection: &Connection, id: &str) -> Result<(), AppError> {
    let changed = connection.execute("DELETE FROM playlists WHERE id = ?1", [id])?;
    if changed == 0 {
        return Err(AppError::Invalid("playlist introuvable".to_string()));
    }
    Ok(())
}

pub fn detail(connection: &Connection, id: &str) -> Result<PlaylistDetail, AppError> {
    let playlist = summary(connection, id)?
        .ok_or_else(|| AppError::Invalid("playlist introuvable".to_string()))?;

    let mut statement = connection.prepare(
        "SELECT pi.track_id, pi.source_id, pi.remote_id, pi.title, pi.artist,
                pi.album, pi.album_id, pi.artist_id, pi.cover_key, pi.duration_ms,
                pi.disc, pi.track_no,
                t.path, t.title, ar.name, al.title, al.id, al.cover_key, ar.id,
                t.disc, t.position, t.duration_ms
         FROM playlist_items pi
         LEFT JOIN tracks t ON t.id = pi.track_id
         LEFT JOIN artists ar ON ar.id = t.artist_id
         LEFT JOIN albums al ON al.id = t.album_id
         WHERE pi.playlist_id = ?1
         ORDER BY pi.position",
    )?;

    let rows = statement.query_map([id], |row| {
        let stored_title: String = row.get(3)?;
        let stored_artist: Option<String> = row.get(4)?;
        let stored_album: Option<String> = row.get(5)?;
        let stored_album_id: Option<String> = row.get(6)?;
        let stored_artist_id: Option<String> = row.get(7)?;
        let stored_cover: Option<String> = row.get(8)?;
        let stored_duration: i64 = row.get(9)?;
        let stored_disc: i64 = row.get(10)?;
        let stored_track_no: i64 = row.get(11)?;

        let path: Option<String> = row.get(12)?;
        let local_title: Option<String> = row.get(13)?;
        let local_artist: Option<String> = row.get(14)?;
        let local_album: Option<String> = row.get(15)?;
        let local_album_id: Option<String> = row.get(16)?;
        let local_cover: Option<String> = row.get(17)?;
        let local_artist_id: Option<String> = row.get(18)?;
        let local_disc: Option<i64> = row.get(19)?;
        let local_track_no: Option<i64> = row.get(20)?;
        let local_duration: Option<i64> = row.get(21)?;

        if let (Some(path), Some(track_id)) = (path, row.get::<_, Option<String>>(0)?) {
            return Ok(Some(TrackSummary {
                id: track_id,
                title: local_title.unwrap_or(stored_title),
                artist: local_artist.or(stored_artist),
                album: local_album.or(stored_album),
                album_id: local_album_id.or(stored_album_id),
                artist_id: local_artist_id.or(stored_artist_id),
                cover_key: local_cover.or(stored_cover),
                disc: local_disc.unwrap_or(stored_disc).max(0) as u32,
                position: local_track_no.unwrap_or(stored_track_no).max(0) as u32,
                duration_ms: local_duration.unwrap_or(stored_duration).max(0) as u64,
                uri: path,
                source_id: None,
                remote_id: None,
                remote: false,
                cached: false,
            }));
        }

        let source_id: Option<i64> = row.get(1)?;
        let remote_id: Option<String> = row.get(2)?;
        let Some((source_id, remote_id)) = source_id.zip(remote_id) else {
            return Ok(None);
        };

        Ok(Some(TrackSummary {
            id: remote_id.clone(),
            title: stored_title,
            artist: stored_artist,
            album: stored_album,
            album_id: stored_album_id,
            artist_id: stored_artist_id,
            cover_key: stored_cover,
            disc: stored_disc.max(0) as u32,
            position: stored_track_no.max(0) as u32,
            duration_ms: stored_duration.max(0) as u64,
            uri: String::new(),
            source_id: Some(source_id),
            remote_id: Some(remote_id),
            remote: true,
            cached: false,
        }))
    })?;

    let mut tracks = Vec::new();
    for row in rows {
        if let Some(track) = row? {
            tracks.push(track);
        }
    }

    Ok(PlaylistDetail { playlist, tracks })
}

pub fn add_tracks(
    connection: &Connection,
    id: &str,
    tracks: &[PlaylistTrackInput],
) -> Result<PlaylistDetail, AppError> {
    if summary(connection, id)?.is_none() {
        return Err(AppError::Invalid("playlist introuvable".to_string()));
    }
    if tracks.is_empty() {
        return Err(AppError::Invalid("aucun titre à ajouter".to_string()));
    }

    let transaction = connection.unchecked_transaction()?;
    let start: i64 = transaction.query_row(
        "SELECT COALESCE(MAX(position) + 1, 0) FROM playlist_items WHERE playlist_id = ?1",
        [id],
        |row| row.get(0),
    )?;

    for (offset, track) in tracks.iter().enumerate() {
        let (track_id, source_id, remote_id) = match (&track.source_id, &track.remote_id) {
            (Some(source_id), Some(remote_id)) => (None, Some(*source_id), Some(remote_id)),
            _ => (Some(track.id.as_str()), None, None),
        };

        transaction.execute(
            "INSERT INTO playlist_items (
                 playlist_id, position, track_id, source_id, remote_id, title,
                 artist, album, album_id, artist_id, cover_key, duration_ms, disc, track_no
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                id,
                start + offset as i64,
                track_id,
                source_id,
                remote_id,
                track.title,
                track.artist,
                track.album,
                track.album_id,
                track.artist_id,
                track.cover_key,
                track.duration_ms as i64,
                track.disc,
                track.position,
            ],
        )?;
    }

    transaction.execute(
        "UPDATE playlists SET updated_at = ?2 WHERE id = ?1",
        params![id, now()],
    )?;
    transaction.commit()?;

    detail(connection, id)
}

pub fn remove(connection: &Connection, id: &str, index: u32) -> Result<PlaylistDetail, AppError> {
    let mut items = load_items(connection, id)?;
    if index as usize >= items.len() {
        return Err(AppError::Invalid(
            "titre introuvable dans la playlist".to_string(),
        ));
    }
    items.remove(index as usize);
    rewrite(connection, id, &items)?;
    detail(connection, id)
}

pub fn move_item(
    connection: &Connection,
    id: &str,
    from: u32,
    to: u32,
) -> Result<PlaylistDetail, AppError> {
    let mut items = load_items(connection, id)?;
    if from as usize >= items.len() || to as usize >= items.len() {
        return Err(AppError::Invalid(
            "déplacement hors de la playlist".to_string(),
        ));
    }
    let item = items.remove(from as usize);
    items.insert(to as usize, item);
    rewrite(connection, id, &items)?;
    detail(connection, id)
}

fn load_items(connection: &Connection, id: &str) -> Result<Vec<Item>, AppError> {
    if summary(connection, id)?.is_none() {
        return Err(AppError::Invalid("playlist introuvable".to_string()));
    }

    let mut statement = connection.prepare(
        "SELECT track_id, source_id, remote_id, title, artist, album, album_id,
                artist_id, cover_key, duration_ms, disc, track_no
         FROM playlist_items
         WHERE playlist_id = ?1
         ORDER BY position",
    )?;

    let rows = statement.query_map([id], |row| {
        Ok(Item {
            track_id: row.get(0)?,
            source_id: row.get(1)?,
            remote_id: row.get(2)?,
            title: row.get(3)?,
            artist: row.get(4)?,
            album: row.get(5)?,
            album_id: row.get(6)?,
            artist_id: row.get(7)?,
            cover_key: row.get(8)?,
            duration_ms: row.get(9)?,
            disc: row.get(10)?,
            track_no: row.get(11)?,
        })
    })?;

    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(items)
}

/// Réécrit entièrement l'ordre (les positions forment une clé primaire : une
/// mise à jour en place entrerait en conflit).
fn rewrite(connection: &Connection, id: &str, items: &[Item]) -> Result<(), AppError> {
    let transaction = connection.unchecked_transaction()?;
    transaction.execute("DELETE FROM playlist_items WHERE playlist_id = ?1", [id])?;

    for (position, item) in items.iter().enumerate() {
        transaction.execute(
            "INSERT INTO playlist_items (
                 playlist_id, position, track_id, source_id, remote_id, title,
                 artist, album, album_id, artist_id, cover_key, duration_ms, disc, track_no
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                id,
                position as i64,
                item.track_id,
                item.source_id,
                item.remote_id,
                item.title,
                item.artist,
                item.album,
                item.album_id,
                item.artist_id,
                item.cover_key,
                item.duration_ms,
                item.disc,
                item.track_no,
            ],
        )?;
    }

    transaction.execute(
        "UPDATE playlists SET updated_at = ?2 WHERE id = ?1",
        params![id, now()],
    )?;
    transaction.commit()?;
    Ok(())
}

fn summary(connection: &Connection, id: &str) -> Result<Option<PlaylistSummary>, AppError> {
    let playlist = connection
        .query_row(
            "SELECT p.id, p.name,
                (SELECT COUNT(*) FROM playlist_items pi WHERE pi.playlist_id = p.id),
                COALESCE((
                    SELECT SUM(CASE WHEN t.id IS NOT NULL THEN t.duration_ms ELSE pi.duration_ms END)
                    FROM playlist_items pi LEFT JOIN tracks t ON t.id = pi.track_id
                    WHERE pi.playlist_id = p.id
                ), 0),
                p.updated_at
             FROM playlists p WHERE p.id = ?1",
            [id],
            |row| {
                Ok(PlaylistSummary {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    track_count: row.get::<_, i64>(2)? as u32,
                    duration_ms: row.get::<_, i64>(3)? as u64,
                    updated_at: row.get(4)?,
                })
            },
        )
        .optional()?;
    Ok(playlist)
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::*;
    use crate::library::db;

    fn connection() -> Connection {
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
                "INSERT INTO sources (id, kind, label, base_url, username, secret, created_at)
                 VALUES (2, 'subsonic', 'Serveur', 'https://nav.example', 'u', 's', 0)",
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

        for index in 1..=3 {
            connection
                .execute(
                    "INSERT INTO tracks (id, source_id, album_id, artist_id, title,
                        position, duration_ms, path)
                     VALUES (?1, 1, 'al1', 'ar1', ?2, ?3, 1000, ?4)",
                    params![
                        format!("t{index}"),
                        format!("Titre {index}"),
                        index,
                        format!("/tmp/{index}.wav")
                    ],
                )
                .unwrap();
        }
        connection
    }

    fn local_input(id: &str) -> PlaylistTrackInput {
        PlaylistTrackInput {
            id: id.to_string(),
            title: format!("Titre {id}"),
            artist: Some("Artiste".to_string()),
            album: Some("Album".to_string()),
            album_id: Some("al1".to_string()),
            artist_id: Some("ar1".to_string()),
            cover_key: None,
            duration_ms: 1_000,
            disc: 1,
            position: 1,
            source_id: None,
            remote_id: None,
        }
    }

    fn remote_input(id: &str) -> PlaylistTrackInput {
        PlaylistTrackInput {
            id: id.to_string(),
            title: format!("Distant {id}"),
            artist: Some("Artiste distant".to_string()),
            album: Some("Album distant".to_string()),
            album_id: Some("r-album".to_string()),
            artist_id: Some("r-artist".to_string()),
            cover_key: Some("subsonic:2:cover".to_string()),
            duration_ms: 5_000,
            disc: 1,
            position: 1,
            source_id: Some(2),
            remote_id: Some(id.to_string()),
        }
    }

    fn ids(detail: &PlaylistDetail) -> Vec<&str> {
        detail
            .tracks
            .iter()
            .map(|track| track.id.as_str())
            .collect()
    }

    #[test]
    fn cycle_complet_d_une_playlist() {
        let connection = connection();

        let playlist = create(&connection, "  Mes hits  ").unwrap();
        assert_eq!(playlist.name, "Mes hits");

        let detail = add_tracks(
            &connection,
            &playlist.id,
            &[local_input("t1"), local_input("t2"), local_input("t3")],
        )
        .unwrap();
        assert_eq!(ids(&detail), ["t1", "t2", "t3"]);
        assert_eq!(detail.playlist.track_count, 3);
        assert_eq!(detail.playlist.duration_ms, 3_000);

        let detail = remove(&connection, &playlist.id, 1).unwrap();
        assert_eq!(ids(&detail), ["t1", "t3"]);

        let detail = move_item(&connection, &playlist.id, 0, 1).unwrap();
        assert_eq!(ids(&detail), ["t3", "t1"]);

        rename(&connection, &playlist.id, "Nouveau nom").unwrap();
        assert_eq!(list(&connection).unwrap()[0].name, "Nouveau nom");

        delete(&connection, &playlist.id).unwrap();
        assert!(list(&connection).unwrap().is_empty());
    }

    #[test]
    fn melange_local_et_distant() {
        let connection = connection();
        let playlist = create(&connection, "Mixte").unwrap();

        let detail = add_tracks(
            &connection,
            &playlist.id,
            &[local_input("t1"), remote_input("so1")],
        )
        .unwrap();

        assert_eq!(ids(&detail), ["t1", "so1"]);
        assert_eq!(detail.playlist.duration_ms, 6_000);

        let remote = &detail.tracks[1];
        assert!(remote.remote);
        assert_eq!(remote.source_id, Some(2));
        assert_eq!(remote.remote_id.as_deref(), Some("so1"));
        assert_eq!(remote.title, "Distant so1");
        assert!(remote.uri.is_empty(), "URI résolue par la commande");

        let detail = move_item(&connection, &playlist.id, 1, 0).unwrap();
        assert_eq!(ids(&detail), ["so1", "t1"]);

        let detail = remove(&connection, &playlist.id, 0).unwrap();
        assert_eq!(ids(&detail), ["t1"]);
    }

    #[test]
    fn refuse_les_operations_invalides() {
        let connection = connection();
        let playlist = create(&connection, "Test").unwrap();

        assert!(create(&connection, "   ").is_err());
        assert!(rename(&connection, "inconnue", "X").is_err());
        assert!(delete(&connection, "inconnue").is_err());
        assert!(detail(&connection, "inconnue").is_err());
        assert!(add_tracks(&connection, &playlist.id, &[]).is_err());
        assert!(remove(&connection, &playlist.id, 0).is_err());
        assert!(move_item(&connection, &playlist.id, 0, 1).is_err());
        assert!(add_tracks(&connection, &playlist.id, &[local_input("absent")]).is_err());
    }
}
