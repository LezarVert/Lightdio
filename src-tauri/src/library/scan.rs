//! Scan d'une source locale : parcours, extraction des tags, mise à jour de la base.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use lofty::prelude::{Accessor, AudioFile, ItemKey, TaggedFileExt};
use lofty::probe::Probe;
use rayon::prelude::*;
use rusqlite::{Connection, params};
use serde::Serialize;
use uuid::Uuid;

use super::SourceRow;
use crate::artwork;
use crate::error::AppError;

const AUDIO_EXTENSIONS: [&str; 14] = [
    "mp3", "flac", "wav", "ogg", "oga", "opus", "m4a", "aac", "ape", "wv", "dsf", "dff", "aiff",
    "aif",
];

/// Incrémenter quand les tags extraits changent : les fichiers inchangés sont
/// reparcourus une fois pour remplir les nouvelles colonnes.
const METADATA_VERSION: i64 = 1;

/// `(id, taille, mtime, version des métadonnées)` d'une piste existante.
type ExistingTrack = (String, i64, i64, i64);
type ExistingTracks = HashMap<String, ExistingTrack>;

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanSummary {
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    pub skipped: usize,
    pub errors: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgress {
    pub phase: String,
    pub done: usize,
    pub total: usize,
    pub current: String,
}

/// Le scanner ne connaît ni Tauri ni l'interface : il reçoit la base, le dossier
/// d'artwork et un callback de progression. C'est ce qui le rend testable.
pub struct Scanner<'a> {
    pub connection: &'a Mutex<Connection>,
    pub artwork_dir: &'a Path,
    pub on_progress: &'a (dyn Fn(ScanProgress) + Sync),
}

struct FileEntry {
    path: String,
    size: i64,
    mtime: i64,
}

struct ParsedTrack {
    folder: String,
    path: String,
    size: i64,
    mtime: i64,
    title: String,
    artist: String,
    album: String,
    genre: Option<String>,
    year: Option<u32>,
    disc: u32,
    position: u32,
    duration_ms: i64,
    codec: Option<String>,
    bitrate: Option<u32>,
    sample_rate: Option<u32>,
    bits: Option<u32>,
    channels: Option<u32>,
    picture: Option<Vec<u8>>,
}

impl Scanner<'_> {
    pub fn scan(&self, sources: &[SourceRow]) -> Result<ScanSummary, AppError> {
        let mut summary = ScanSummary::default();

        for source in sources {
            let partial = self.scan_source(source)?;
            summary.added += partial.added;
            summary.updated += partial.updated;
            summary.removed += partial.removed;
            summary.skipped += partial.skipped;
            summary.errors += partial.errors;
            summary.total += partial.total;
        }

        Ok(summary)
    }

    fn scan_source(&self, source: &SourceRow) -> Result<ScanSummary, AppError> {
        let root = PathBuf::from(&source.root_path);
        // Un disque débranché ne doit pas vider la bibliothèque : sans dossier
        // racine, on signale l'erreur et on laisse les morceaux existants en place.
        if !root.is_dir() {
            return Err(AppError::Invalid(format!(
                "dossier introuvable : {}",
                source.root_path
            )));
        }

        let entries = collect_files(&root);
        let total = entries.len();

        self.progress("scan", 0, total, "");

        let existing = self.existing_tracks(source.id)?;
        let present: HashSet<String> = entries.iter().map(|entry| entry.path.clone()).collect();

        let mut to_parse = Vec::new();
        let mut summary = ScanSummary {
            total,
            ..ScanSummary::default()
        };

        for entry in entries {
            match existing.get(&entry.path) {
                Some((_, size, mtime, metadata_version))
                    if *size == entry.size
                        && *mtime == entry.mtime
                        && *metadata_version >= METADATA_VERSION =>
                {
                    summary.skipped += 1;
                }
                _ => to_parse.push(entry),
            }
        }

        // Extraction des tags en parallèle : c'est l'étape coûteuse.
        let parsed: Mutex<Vec<ParsedTrack>> = Mutex::new(Vec::with_capacity(to_parse.len()));
        let done = AtomicUsize::new(0);
        let parse_total = to_parse.len();

        to_parse.par_iter().for_each(|entry| {
            if let Some(track) = parse_file(entry) {
                parsed.lock().unwrap().push(track);
            }

            let processed = done.fetch_add(1, Ordering::Relaxed) + 1;
            if processed.is_multiple_of(25) || processed == parse_total {
                self.progress("scan", processed, total, &entry.path);
            }
        });

        let parsed = parsed.into_inner().unwrap();
        summary.errors = parse_total.saturating_sub(parsed.len());

        let mut by_folder: BTreeMap<String, Vec<ParsedTrack>> = BTreeMap::new();
        for track in parsed {
            by_folder
                .entry(track.folder.clone())
                .or_default()
                .push(track);
        }

        self.write_albums(source, &existing, &present, by_folder, &mut summary)?;

        self.progress("done", total, total, "");
        Ok(summary)
    }

    fn existing_tracks(&self, source_id: i64) -> Result<ExistingTracks, AppError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, path, size, mtime, metadata_version FROM tracks WHERE source_id = ?1",
        )?;

        let rows = statement.query_map([source_id], |row| {
            Ok((
                row.get::<_, String>(1)?,
                (
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, i64>(4)?,
                ),
            ))
        })?;

        let mut map = HashMap::new();
        for row in rows {
            let (path, value) = row?;
            map.insert(path, value);
        }
        Ok(map)
    }

    fn write_albums(
        &self,
        source: &SourceRow,
        existing: &ExistingTracks,
        present: &HashSet<String>,
        albums: BTreeMap<String, Vec<ParsedTrack>>,
        summary: &mut ScanSummary,
    ) -> Result<(), AppError> {
        // Les fichiers inchangés (donc non reparsés) restent valides : on les marque
        // comme vus, sinon un scan sans nouveauté viderait la bibliothèque.
        let mut seen: HashSet<String> = existing
            .iter()
            .filter(|(path, _)| present.contains(*path))
            .map(|(_, (id, _, _, _))| id.clone())
            .collect();

        // Un fichier déplacé garde son identifiant : on l'apparie par (taille, mtime).
        let mut moved: HashMap<(i64, i64), String> = existing
            .iter()
            .filter(|(path, _)| !Path::new(path).exists())
            .map(|(_, (id, size, mtime, _))| ((*size, *mtime), id.clone()))
            .collect();

        let connection = self.lock()?;
        let transaction = connection.unchecked_transaction()?;

        for (folder, tracks) in albums {
            let artist_name = dominant_artist(&tracks);
            let album_title = tracks
                .iter()
                .map(|track| track.album.trim())
                .find(|title| !title.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| folder_name(&folder));
            let year = tracks.iter().find_map(|track| track.year);

            let cover_key = tracks
                .iter()
                .find_map(|track| track.picture.as_deref())
                .and_then(|bytes| artwork::store(self.artwork_dir, bytes));

            let artist_id = Uuid::new_v5(
                &Uuid::NAMESPACE_OID,
                format!("artist:{}:{}", source.id, artist_name).as_bytes(),
            )
            .to_string();
            let album_id = Uuid::new_v5(&Uuid::NAMESPACE_OID, format!("album:{folder}").as_bytes())
                .to_string();

            transaction.execute(
                "INSERT INTO artists (id, source_id, name, sort_name) VALUES (?1, ?2, ?3, ?3)
                 ON CONFLICT(id) DO UPDATE SET name = excluded.name",
                params![artist_id, source.id, artist_name],
            )?;

            transaction.execute(
                "INSERT INTO albums (id, source_id, artist_id, folder, title, year, cover_key, added_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET
                    artist_id = excluded.artist_id,
                    title = excluded.title,
                    year = excluded.year,
                    cover_key = COALESCE(excluded.cover_key, albums.cover_key)",
                params![
                    album_id,
                    source.id,
                    artist_id,
                    folder,
                    album_title,
                    year,
                    cover_key,
                    now()
                ],
            )?;

            for track in &tracks {
                let track_artist_id = Uuid::new_v5(
                    &Uuid::NAMESPACE_OID,
                    format!("artist:{}:{}", source.id, track.artist).as_bytes(),
                )
                .to_string();

                transaction.execute(
                    "INSERT INTO artists (id, source_id, name, sort_name) VALUES (?1, ?2, ?3, ?3)
                     ON CONFLICT(id) DO UPDATE SET name = excluded.name",
                    params![track_artist_id, source.id, track.artist],
                )?;

                match existing.get(&track.path) {
                    Some((id, _, _, _)) => {
                        update_track(&transaction, id, &album_id, &track_artist_id, track)?;
                        seen.insert(id.clone());
                        summary.updated += 1;
                    }
                    None => match moved.remove(&(track.size, track.mtime)) {
                        Some(id) => {
                            update_track(&transaction, &id, &album_id, &track_artist_id, track)?;
                            transaction.execute(
                                "UPDATE tracks SET path = ?1 WHERE id = ?2",
                                params![track.path, id],
                            )?;
                            seen.insert(id);
                            summary.updated += 1;
                        }
                        None => {
                            let id = Uuid::new_v4().to_string();
                            transaction.execute(
                                "INSERT INTO tracks (
                                    id, source_id, album_id, artist_id, title, disc, position,
                                    duration_ms, path, size, mtime, codec, bitrate, sample_rate,
                                    bits, channels, genre, metadata_version
                                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
                                params![
                                    id,
                                    source.id,
                                    album_id,
                                    track_artist_id,
                                    track.title,
                                    track.disc,
                                    track.position,
                                    track.duration_ms,
                                    track.path,
                                    track.size,
                                    track.mtime,
                                    track.codec,
                                    track.bitrate,
                                    track.sample_rate,
                                    track.bits,
                                    track.channels,
                                    track.genre,
                                    METADATA_VERSION
                                ],
                            )?;
                            seen.insert(id);
                            summary.added += 1;
                        }
                    },
                }
            }
        }

        // Fichiers disparus du disque (hors fichiers déplacés).
        for (id, _, _, _) in existing.values() {
            if !seen.contains(id) {
                transaction.execute("DELETE FROM tracks WHERE id = ?1", [id])?;
                summary.removed += 1;
            }
        }

        transaction.execute(
            "UPDATE albums SET
                track_count = (SELECT COUNT(*) FROM tracks WHERE tracks.album_id = albums.id),
                duration_ms = (SELECT COALESCE(SUM(duration_ms), 0) FROM tracks WHERE tracks.album_id = albums.id),
                disc_count = (SELECT COALESCE(MAX(disc), 1) FROM tracks WHERE tracks.album_id = albums.id),
                genre = (
                    SELECT t.genre FROM tracks t
                    WHERE t.album_id = albums.id
                      AND t.genre IS NOT NULL
                      AND TRIM(t.genre) <> ''
                    GROUP BY t.genre COLLATE NOCASE
                    ORDER BY COUNT(*) DESC, t.genre COLLATE NOCASE
                    LIMIT 1
                )
             WHERE source_id = ?1",
            [source.id],
        )?;

        transaction.execute(
            "DELETE FROM albums
             WHERE source_id = ?1
               AND NOT EXISTS (SELECT 1 FROM tracks WHERE tracks.album_id = albums.id)",
            [source.id],
        )?;

        transaction.execute(
            "DELETE FROM artists
             WHERE source_id = ?1
               AND NOT EXISTS (SELECT 1 FROM tracks WHERE tracks.artist_id = artists.id)",
            [source.id],
        )?;

        transaction.commit()?;
        Ok(())
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>, AppError> {
        self.connection
            .lock()
            .map_err(|_| AppError::Invalid("base de données verrouillée".to_string()))
    }

    fn progress(&self, phase: &str, done: usize, total: usize, current: &str) {
        (self.on_progress)(ScanProgress {
            phase: phase.to_string(),
            done,
            total,
            current: current.to_string(),
        });
    }
}

fn update_track(
    transaction: &Connection,
    id: &str,
    album_id: &str,
    artist_id: &str,
    track: &ParsedTrack,
) -> Result<(), AppError> {
    transaction.execute(
        "UPDATE tracks SET
            album_id = ?1, artist_id = ?2, title = ?3, disc = ?4, position = ?5,
            duration_ms = ?6, size = ?7, mtime = ?8, codec = ?9, bitrate = ?10,
            sample_rate = ?11, bits = ?12, channels = ?13, genre = ?14,
            metadata_version = ?15
         WHERE id = ?16",
        params![
            album_id,
            artist_id,
            track.title,
            track.disc,
            track.position,
            track.duration_ms,
            track.size,
            track.mtime,
            track.codec,
            track.bitrate,
            track.sample_rate,
            track.bits,
            track.channels,
            track.genre,
            METADATA_VERSION,
            id
        ],
    )?;
    Ok(())
}

fn collect_files(root: &Path) -> Vec<FileEntry> {
    walkdir::WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .filter(|entry| is_audio(entry.path()))
        .filter_map(|entry| {
            let metadata = entry.metadata().ok()?;
            let mtime = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|duration| duration.as_millis() as i64)
                .unwrap_or(0);
            Some(FileEntry {
                path: entry.path().to_string_lossy().to_string(),
                size: metadata.len() as i64,
                mtime,
            })
        })
        .collect()
}

fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| AUDIO_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn parse_file(entry: &FileEntry) -> Option<ParsedTrack> {
    let path = Path::new(&entry.path);
    let folder = path
        .parent()
        .map(|parent| parent.to_string_lossy().to_string())
        .unwrap_or_default();

    let tagged = Probe::open(path).ok().and_then(|probe| probe.read().ok());

    let mut title = None;
    let mut artist = None;
    let mut album = None;
    let mut album_artist = None;
    let mut genre = None;
    let mut year = None;
    let mut disc = 0;
    let mut position = 0;
    let mut picture = None;
    let mut duration_ms = 0;
    let mut bitrate = None;
    let mut sample_rate = None;
    let mut bits = None;
    let mut channels = None;

    if let Some(tagged) = &tagged {
        let properties = tagged.properties();
        duration_ms = properties.duration().as_millis() as i64;
        bitrate = properties.audio_bitrate();
        sample_rate = properties.sample_rate();
        bits = properties.bit_depth().map(u32::from);
        channels = properties.channels().map(u32::from);

        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            title = tag.title().map(|value| value.to_string());
            artist = tag.artist().map(|value| value.to_string());
            album = tag.album().map(|value| value.to_string());
            album_artist = tag.get_string(ItemKey::AlbumArtist).map(str::to_string);
            genre = tag.genre().and_then(|value| normalize_genre(&value));
            year = tag.date().map(|date| date.year as u32);
            disc = tag.disk().unwrap_or(0);
            position = tag.track().unwrap_or(0);
            picture = tag
                .pictures()
                .first()
                .map(|picture| picture.data().to_vec());
        }
    }

    let file_stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .unwrap_or_else(|| "Sans titre".to_string());
    let (name_position, name_title) = split_track_name(&file_stem);

    let folder_name = path
        .parent()
        .and_then(Path::file_name)
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "Sans album".to_string());
    let parent_name = path
        .parent()
        .and_then(Path::parent)
        .and_then(Path::file_name)
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "Artiste inconnu".to_string());

    let artist = album_artist
        .filter(|value| !value.trim().is_empty())
        .or(artist)
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(parent_name);

    Some(ParsedTrack {
        folder,
        path: entry.path.clone(),
        size: entry.size,
        mtime: entry.mtime,
        title: title
            .filter(|value| !value.trim().is_empty())
            .unwrap_or(name_title),
        artist,
        album: album
            .filter(|value| !value.trim().is_empty())
            .unwrap_or(folder_name),
        genre,
        year,
        disc: disc.max(1),
        position: if position > 0 {
            position
        } else {
            name_position
        },
        duration_ms,
        codec: path
            .extension()
            .and_then(|extension| extension.to_str())
            .map(|extension| extension.to_ascii_lowercase()),
        bitrate,
        sample_rate,
        bits,
        channels,
        picture,
    })
}

/// Ne garde qu'un genre principal : les tags séparés par `;`, `,` ou un
/// caractère nul deviennent une seule étiquette lisible.
fn normalize_genre(value: &str) -> Option<String> {
    let primary = value
        .split([',', ';', '\0'])
        .map(str::trim)
        .find(|part| !part.is_empty())?;
    Some(primary.to_string())
}

/// « 03 - Titre » → (3, "Titre").
fn split_track_name(stem: &str) -> (u32, String) {
    let digits: String = stem.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() || digits.len() > 3 {
        return (0, stem.to_string());
    }

    let rest = &stem[digits.len()..];
    let rest = rest.trim_start_matches([' ', '-', '.', '_']);
    if rest.is_empty() {
        return (0, stem.to_string());
    }

    (digits.parse().unwrap_or(0), rest.to_string())
}

fn dominant_artist(tracks: &[ParsedTrack]) -> String {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for track in tracks {
        *counts.entry(track.artist.as_str()).or_default() += 1;
    }
    counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(name, _)| name.to_string())
        .unwrap_or_else(|| "Artiste inconnu".to_string())
}

fn folder_name(folder: &str) -> String {
    Path::new(folder)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "Sans album".to_string())
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::library::{db, query};

    fn temp_dir(name: &str) -> PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "lightdio-{name}-{}-{}",
            std::process::id(),
            Uuid::new_v4()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        directory
    }

    fn write_wav(path: &Path) {
        let sample_rate: u32 = 8_000;
        let frames = sample_rate / 5; // 200 ms
        let mut data = Vec::with_capacity((frames * 2) as usize);
        for frame in 0..frames {
            let time = frame as f32 / sample_rate as f32;
            let sample = (time * 440.0 * std::f32::consts::TAU).sin() * 0.2;
            data.extend_from_slice(&((sample * i16::MAX as f32) as i16).to_le_bytes());
        }

        let mut file = Vec::new();
        file.extend_from_slice(b"RIFF");
        file.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        file.extend_from_slice(b"WAVEfmt ");
        file.extend_from_slice(&16u32.to_le_bytes());
        file.extend_from_slice(&1u16.to_le_bytes());
        file.extend_from_slice(&1u16.to_le_bytes());
        file.extend_from_slice(&sample_rate.to_le_bytes());
        file.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        file.extend_from_slice(&2u16.to_le_bytes());
        file.extend_from_slice(&16u16.to_le_bytes());
        file.extend_from_slice(b"data");
        file.extend_from_slice(&(data.len() as u32).to_le_bytes());
        file.extend_from_slice(&data);

        std::fs::write(path, file).unwrap();
    }

    struct Fixture {
        root: PathBuf,
        music: PathBuf,
        connection: Mutex<Connection>,
        artwork: PathBuf,
        sources: Vec<SourceRow>,
    }

    impl Fixture {
        fn new() -> Self {
            let root = temp_dir("scan");
            let music = root.join("Musique");
            let artworks = root.join("artwork");
            std::fs::create_dir_all(&artworks).unwrap();

            for (artist, album, tracks) in [
                (
                    "Artiste A",
                    "Album Un",
                    vec!["01 - Premier", "02 - Deuxieme"],
                ),
                ("Artiste A", "Album Deux", vec!["01 - Troisieme"]),
                (
                    "Artiste B",
                    "Album Trois",
                    vec!["01 - Quatrieme", "02 - Cinquieme"],
                ),
            ] {
                let directory = music.join(artist).join(album);
                std::fs::create_dir_all(&directory).unwrap();
                for track in tracks {
                    write_wav(&directory.join(format!("{track}.wav")));
                }
            }

            let connection = Mutex::new(db::open(&root.join("db.sqlite3")).unwrap());
            connection
                .lock()
                .unwrap()
                .execute(
                    "INSERT INTO sources (kind, label, root_path, created_at)
                     VALUES ('local', 'Test', ?1, ?2)",
                    params![music.to_string_lossy(), now()],
                )
                .unwrap();

            Self {
                root,
                music: music.clone(),
                connection,
                artwork: artworks,
                sources: vec![SourceRow {
                    id: 1,
                    root_path: music.to_string_lossy().to_string(),
                }],
            }
        }

        fn scanner(&self) -> Scanner<'_> {
            Scanner {
                connection: &self.connection,
                artwork_dir: &self.artwork,
                on_progress: &|_| {},
            }
        }

        fn stats(&self) -> query::LibraryStats {
            query::stats(&self.connection.lock().unwrap()).unwrap()
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn scan_complet_incremental_suppression_et_deplacement() {
        let fixture = Fixture::new();
        let scanner = fixture.scanner();

        // 1. Premier scan : tout est nouveau.
        let summary = scanner.scan(&fixture.sources).unwrap();
        assert_eq!(summary.total, 5);
        assert_eq!(summary.added, 5);
        assert_eq!(summary.errors, 0);

        let stats = fixture.stats();
        assert_eq!(stats.tracks, 5);
        assert_eq!(stats.albums, 3);
        assert_eq!(stats.artists, 2);

        // Les métadonnées sont déduites de l'arborescence.
        let album = query::albums(
            &fixture.connection.lock().unwrap(),
            query::AlbumSort::Title,
            0,
            10,
        )
        .unwrap();
        assert_eq!(album.len(), 3);
        assert_eq!(album[0].title, "Album Deux");
        assert_eq!(album[0].artist.as_deref(), Some("Artiste A"));
        assert_eq!(album[0].track_count, 1);

        // La recherche FTS retrouve un titre.
        let results =
            query::search_tracks(&fixture.connection.lock().unwrap(), "Quatrieme", 10).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].position, 1);

        // 2. Deuxième scan : rien n'a changé.
        let summary = scanner.scan(&fixture.sources).unwrap();
        assert_eq!(summary.skipped, 5);
        assert_eq!(summary.added, 0);
        assert_eq!(summary.updated, 0);

        // 3. Suppression d'un fichier.
        std::fs::remove_file(
            fixture
                .music
                .join("Artiste B/Album Trois/02 - Cinquieme.wav"),
        )
        .unwrap();
        let summary = scanner.scan(&fixture.sources).unwrap();
        assert_eq!(summary.removed, 1);
        assert_eq!(fixture.stats().tracks, 4);

        // 4. Déplacement : l'identifiant doit être conservé.
        let id_before: String = fixture
            .connection
            .lock()
            .unwrap()
            .query_row(
                "SELECT id FROM tracks WHERE title = 'Quatrieme'",
                [],
                |row| row.get(0),
            )
            .unwrap();

        std::fs::rename(
            fixture
                .music
                .join("Artiste B/Album Trois/01 - Quatrieme.wav"),
            fixture
                .music
                .join("Artiste B/Album Trois/01 - Quatrieme (live).wav"),
        )
        .unwrap();

        let summary = scanner.scan(&fixture.sources).unwrap();
        assert_eq!(summary.updated, 1);
        assert_eq!(summary.removed, 0);

        let id_after: String = fixture
            .connection
            .lock()
            .unwrap()
            .query_row(
                "SELECT id FROM tracks WHERE path LIKE '%Quatrieme (live).wav'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(id_before, id_after, "un fichier déplacé garde son id");
    }

    #[test]
    fn un_dossier_absent_ne_vide_pas_la_bibliotheque() {
        let fixture = Fixture::new();
        let scanner = fixture.scanner();
        scanner.scan(&fixture.sources).unwrap();
        assert_eq!(fixture.stats().tracks, 5);

        std::fs::remove_dir_all(&fixture.music).unwrap();
        let result = scanner.scan(&fixture.sources);

        assert!(
            matches!(result, Err(AppError::Invalid(message)) if message.contains("introuvable")),
            "un dossier absent doit être signalé"
        );
        assert_eq!(
            fixture.stats().tracks,
            5,
            "la bibliothèque ne doit pas être vidée"
        );
    }

    #[test]
    fn une_base_verrouillee_est_signalee() {
        let root = temp_dir("locked");
        let empty = root.join("empty");
        std::fs::create_dir_all(&empty).unwrap();

        let connection = Arc::new(Mutex::new(db::open(&root.join("db.sqlite3")).unwrap()));
        let poisoned = Arc::clone(&connection);
        let _ = std::thread::spawn(move || {
            let _guard = poisoned.lock().unwrap();
            panic!("empoisonnement volontaire du verrou");
        })
        .join();

        let scanner = Scanner {
            connection: connection.as_ref(),
            artwork_dir: &root,
            on_progress: &|_| {},
        };
        let sources = vec![SourceRow {
            id: 1,
            root_path: empty.to_string_lossy().to_string(),
        }];

        let result = scanner.scan(&sources);
        assert!(
            matches!(result, Err(AppError::Invalid(message)) if message.contains("verrouillée")),
            "une base empoisonnée doit remonter une erreur propre"
        );

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    #[ignore = "génère 10 000 fichiers ; vérification de performance manuelle"]
    fn scan_dix_mille_fichiers() {
        let root = temp_dir("perf");
        let music = root.join("Musique");
        let artworks = root.join("artwork");
        std::fs::create_dir_all(&artworks).unwrap();

        for artist in 0..20 {
            for album in 0..10 {
                let directory = music
                    .join(format!("Artiste {artist:02}"))
                    .join(format!("Album {album:02}"));
                std::fs::create_dir_all(&directory).unwrap();
                for track in 1..=50 {
                    write_wav(&directory.join(format!("{track:02} - Piste.wav")));
                }
            }
        }

        let connection = Mutex::new(db::open(&root.join("db.sqlite3")).unwrap());
        connection
            .lock()
            .unwrap()
            .execute(
                "INSERT INTO sources (kind, label, root_path, created_at)
                 VALUES ('local', 'Perf', ?1, ?2)",
                params![music.to_string_lossy(), now()],
            )
            .unwrap();

        let sources = vec![SourceRow {
            id: 1,
            root_path: music.to_string_lossy().to_string(),
        }];

        let scanner = Scanner {
            connection: &connection,
            artwork_dir: &artworks,
            on_progress: &|_| {},
        };

        let start = std::time::Instant::now();
        let summary = scanner.scan(&sources).unwrap();
        let elapsed = start.elapsed();

        println!(
            "scan de {} fichiers en {:.2} s ({} ajoutés, {} erreurs)",
            summary.total,
            elapsed.as_secs_f64(),
            summary.added,
            summary.errors
        );

        assert_eq!(summary.total, 10_000);
        assert_eq!(summary.added, 10_000);
        assert!(elapsed.as_secs() < 30, "scan trop lent : {elapsed:?}");

        let search_start = std::time::Instant::now();
        let results = query::search_tracks(&connection.lock().unwrap(), "Piste", 50).unwrap();
        let search_elapsed = search_start.elapsed();
        println!(
            "recherche FTS : {} résultats en {:?}",
            results.len(),
            search_elapsed
        );
        assert!(search_elapsed.as_millis() < 50, "recherche trop lente");

        // Deuxième scan : tout doit être ignoré.
        let start = std::time::Instant::now();
        let summary = scanner.scan(&sources).unwrap();
        println!(
            "rescan incrémental : {} ignorés en {:.2} s",
            summary.skipped,
            start.elapsed().as_secs_f64()
        );
        assert_eq!(summary.skipped, 10_000);

        drop(connection);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn extrait_le_numero_et_le_titre() {
        assert_eq!(split_track_name("03 - Titre"), (3, "Titre".to_string()));
        assert_eq!(
            split_track_name("01. Ouverture"),
            (1, "Ouverture".to_string())
        );
        assert_eq!(split_track_name("12_Truc"), (12, "Truc".to_string()));
        assert_eq!(
            split_track_name("Sans numéro"),
            (0, "Sans numéro".to_string())
        );
        assert_eq!(split_track_name("2024"), (0, "2024".to_string()));
    }

    #[test]
    fn reconnait_les_extensions_audio() {
        assert!(is_audio(Path::new("/a/b.flac")));
        assert!(is_audio(Path::new("/a/b.MP3")));
        assert!(!is_audio(Path::new("/a/b.txt")));
        assert!(!is_audio(Path::new("/a/b")));
    }
}
