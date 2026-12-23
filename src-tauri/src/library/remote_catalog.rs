//! Catalogue distant : import des albums et artistes Subsonic en base, pour
//! qu'ils apparaissent dans les mêmes vues que la bibliothèque locale.

use std::collections::BTreeMap;

use rusqlite::{Connection, params};
use serde::Serialize;

use crate::error::AppError;
use crate::providers::subsonic::RemoteAlbum;

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSummary {
    pub albums: u32,
    pub artists: u32,
}

pub fn replace(
    connection: &Connection,
    source_id: i64,
    albums: &[RemoteAlbum],
) -> Result<CatalogSummary, AppError> {
    let mut artists: BTreeMap<String, (String, u32, Option<String>)> = BTreeMap::new();

    for album in albums {
        let Some(artist_id) = album.artist_id.as_ref() else {
            continue;
        };

        let entry = artists
            .entry(artist_id.clone())
            .or_insert_with(|| (String::new(), 0, None));
        entry.1 += 1;
        if entry.2.is_none() {
            entry.2 = album.cover_art.clone();
        }
        if let Some(name) = album.artist.as_ref().filter(|name| !name.trim().is_empty()) {
            entry.0 = name.clone();
        }
    }

    let transaction = connection.unchecked_transaction()?;
    transaction.execute(
        "DELETE FROM remote_albums WHERE source_id = ?1",
        [source_id],
    )?;
    transaction.execute(
        "DELETE FROM remote_artists WHERE source_id = ?1",
        [source_id],
    )?;

    for album in albums {
        let cover_key = album
            .cover_art
            .as_ref()
            .map(|cover| format!("subsonic:{source_id}:{cover}"));

        transaction.execute(
            "INSERT OR REPLACE INTO remote_albums (
                 source_id, id, name, artist_id, artist_name, year, genre, cover_key,
                 song_count, duration_ms, added_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                source_id,
                album.id,
                album.name,
                album.artist_id,
                album.artist,
                album.year,
                album.genre,
                cover_key,
                album.song_count,
                album.duration.saturating_mul(1_000) as i64,
                parse_created(album.created.as_deref()),
            ],
        )?;
    }

    transaction.execute(
        "UPDATE sources SET catalog_version = 1 WHERE id = ?1",
        [source_id],
    )?;

    for (id, (name, album_count, cover)) in &artists {
        let cover_key = cover
            .as_ref()
            .map(|cover| format!("subsonic:{source_id}:{cover}"));

        transaction.execute(
            "INSERT OR REPLACE INTO remote_artists (source_id, id, name, album_count, cover_key)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![source_id, id, name, album_count, cover_key],
        )?;
    }

    transaction.commit()?;

    Ok(CatalogSummary {
        albums: albums.len() as u32,
        artists: artists.len() as u32,
    })
}

fn parse_created(value: Option<&str>) -> i64 {
    value.and_then(parse_iso_date).unwrap_or_else(super::now)
}

/// Soussonic renvoie `created` sous la forme `2024-05-12T18:30:00.000Z`.
fn parse_iso_date(value: &str) -> Option<i64> {
    let date = value.get(0..10)?;
    let mut parts = date.split('-');
    let year = parts.next()?.parse::<i64>().ok()?;
    let month = parts.next()?.parse::<i64>().ok()?;
    let day = parts.next()?.parse::<i64>().ok()?;

    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }

    Some(days_from_civil(year, month, day) * 86_400)
}

/// Algorithme civil → jours depuis l'époque Unix (Howard Hinnant).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let shifted_month = (month + 9) % 12;
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{db, query};

    fn album(id: &str, artist_id: &str, artist: &str) -> RemoteAlbum {
        RemoteAlbum {
            id: id.to_string(),
            name: format!("Album {id}"),
            artist: Some(artist.to_string()),
            artist_id: Some(artist_id.to_string()),
            year: Some(2024),
            genre: Some("Rock".to_string()),
            cover_art: Some(format!("co-{id}")),
            song_count: 10,
            duration: 600,
            created: Some("2024-05-12T18:30:00.000Z".to_string()),
        }
    }

    #[test]
    fn importe_les_albums_et_agrege_les_artistes() {
        let connection = Connection::open_in_memory().unwrap();
        db::migrate(&connection).unwrap();
        connection
            .execute(
                "INSERT INTO sources (id, kind, label, base_url, username, secret, created_at)
                 VALUES (7, 'subsonic', 'Navidrome', 'https://nav.example', 'u', 's', 0)",
                [],
            )
            .unwrap();

        let albums = vec![
            album("a1", "ar1", "Artiste A"),
            album("a2", "ar1", "Artiste A"),
            album("a3", "ar2", "Artiste B"),
        ];
        let summary = replace(&connection, 7, &albums).unwrap();

        assert_eq!(summary.albums, 3);
        assert_eq!(summary.artists, 2);

        let stored: i64 = connection
            .query_row("SELECT COUNT(*) FROM remote_albums", [], |row| row.get(0))
            .unwrap();
        assert_eq!(stored, 3);

        let (name, count): (String, i64) = connection
            .query_row(
                "SELECT name, album_count FROM remote_artists WHERE id = 'ar1'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(name, "Artiste A");
        assert_eq!(count, 2);

        let added_at: i64 = connection
            .query_row(
                "SELECT added_at FROM remote_albums WHERE id = 'a1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(added_at > 1_700_000_000, "date de création convertie");

        // Les vues unifiées voient bien les albums et artistes distants.
        let albums = query::albums(&connection, query::AlbumSort::Title, 0, 10).unwrap();
        assert_eq!(albums.len(), 3);
        assert!(albums.iter().all(|album| album.remote));
        assert_eq!(albums[0].source_id, Some(7));

        let artists = query::artists(&connection).unwrap();
        assert_eq!(artists.len(), 2);
        assert!(artists.iter().all(|artist| artist.remote));

        let stats = query::stats(&connection).unwrap();
        assert_eq!(stats.albums, 3);
        assert_eq!(stats.artists, 2);
        assert_eq!(stats.tracks, 30);

        let genres = query::genres(&connection).unwrap();
        assert_eq!(genres.len(), 1);
        assert_eq!(genres[0].name, "Rock");
        assert_eq!(genres[0].album_count, 3);

        let version: i64 = connection
            .query_row(
                "SELECT catalog_version FROM sources WHERE id = 7",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(version, 1);
    }

    #[test]
    fn une_date_invalide_retombe_sur_maintenant() {
        assert!(parse_iso_date("pas-une-date").is_none());
        assert!(parse_iso_date("2024-13-01T00:00:00Z").is_none());
        assert!(parse_created(None) > 1_700_000_000);
    }
}
