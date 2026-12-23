//! Commandes de la bibliothèque. Le travail bloquant (SQLite, disque) part
//! dans `spawn_blocking` pour ne jamais bloquer le thread de l'interface.

use tauri::State;

use super::blocking;
use super::sources::remote_track_view;
use crate::error::AppError;
use crate::library::{
    AlbumDetail, AlbumSort, AlbumSummary, ArtistSummary, GenreSummary, Library, LibraryStats,
    SourceSummary, TrackSummary,
};
use crate::providers::subsonic::SubsonicClient;

#[tauri::command]
pub async fn library_add_root(
    library: State<'_, Library>,
    path: String,
) -> Result<Vec<SourceSummary>, AppError> {
    let library = library.inner().clone();
    blocking(move || {
        let source = library.add_root(&path)?;
        library.start_scan(Some(source.id))?;
        library.sources()
    })
    .await
}

#[tauri::command]
pub async fn library_scan(
    library: State<'_, Library>,
    source_id: Option<i64>,
) -> Result<(), AppError> {
    library.inner().start_scan(source_id)
}

#[tauri::command]
pub async fn library_albums(
    library: State<'_, Library>,
    sort: AlbumSort,
    offset: u32,
    limit: u32,
) -> Result<Vec<AlbumSummary>, AppError> {
    let library = library.inner().clone();
    blocking(move || library.albums(sort, offset, limit)).await
}

#[tauri::command]
pub async fn library_album(
    library: State<'_, Library>,
    id: String,
) -> Result<Option<AlbumDetail>, AppError> {
    let library = library.inner().clone();
    blocking(move || library.album(&id)).await
}

#[tauri::command]
pub async fn library_artist_albums(
    library: State<'_, Library>,
    artist_id: String,
) -> Result<Vec<AlbumSummary>, AppError> {
    let library = library.inner().clone();
    blocking(move || library.albums_by_artist(&artist_id)).await
}

#[tauri::command]
pub async fn library_artists(library: State<'_, Library>) -> Result<Vec<ArtistSummary>, AppError> {
    let library = library.inner().clone();
    blocking(move || library.artists()).await
}

#[tauri::command]
pub async fn library_source_artists(
    library: State<'_, Library>,
    source_id: i64,
) -> Result<Vec<ArtistSummary>, AppError> {
    let library = library.inner().clone();
    blocking(move || library.artists_by_source(source_id)).await
}

#[tauri::command]
pub async fn library_search(
    library: State<'_, Library>,
    query: String,
    limit: u32,
) -> Result<Vec<TrackSummary>, AppError> {
    let limit = limit.clamp(1, 200);
    let library = library.inner().clone();

    let local_library = library.clone();
    let term = query.clone();
    let mut results = blocking(move || local_library.search(&term, limit)).await?;

    let sources_library = library.clone();
    let sources = blocking(move || sources_library.subsonic_sources()).await?;

    for source in sources {
        let client = match SubsonicClient::new(&source.base_url, &source.username, &source.secret) {
            Ok(client) => client,
            Err(error) => {
                log::warn!(
                    "recherche distante ignorée (source {}) : {error}",
                    source.id
                );
                continue;
            }
        };

        match client.search_songs(&query, limit).await {
            Ok(songs) => results.extend(
                songs
                    .into_iter()
                    .map(|song| remote_track_view(source.id, &client, song, &library)),
            ),
            Err(error) => {
                log::warn!(
                    "recherche distante impossible (source {}) : {error}",
                    source.id
                );
            }
        }
    }

    Ok(results)
}

#[tauri::command]
pub async fn library_stats(library: State<'_, Library>) -> Result<LibraryStats, AppError> {
    let library = library.inner().clone();
    blocking(move || library.stats()).await
}

#[tauri::command]
pub async fn library_recent(
    library: State<'_, Library>,
    limit: u32,
) -> Result<Vec<TrackSummary>, AppError> {
    let library = library.inner().clone();
    blocking(move || library.recent_tracks(limit)).await
}

#[tauri::command]
pub async fn library_random_albums(
    library: State<'_, Library>,
    limit: u32,
    genre: Option<String>,
) -> Result<Vec<AlbumSummary>, AppError> {
    let genre = clean_genre(genre);
    let library = library.inner().clone();
    blocking(move || library.random_albums(limit, genre.as_deref())).await
}

/// Tirage de morceaux locaux et distants. Chaque source contribue, puis le
/// mélange est tronqué : le résultat reste varié même avec un gros catalogue.
#[tauri::command]
pub async fn library_random_tracks(
    library: State<'_, Library>,
    limit: u32,
    genre: Option<String>,
) -> Result<Vec<TrackSummary>, AppError> {
    let limit = limit.clamp(1, 200);
    let genre = clean_genre(genre);

    let local_library = library.inner().clone();
    let local_genre = genre.clone();
    let mut tracks =
        blocking(move || local_library.random_tracks(limit, local_genre.as_deref())).await?;

    let sources_library = library.inner().clone();
    let sources = blocking(move || sources_library.subsonic_sources()).await?;

    for source in sources {
        let client = match SubsonicClient::new(&source.base_url, &source.username, &source.secret) {
            Ok(client) => client,
            Err(error) => {
                log::warn!("tirage distant ignoré (source {}) : {error}", source.id);
                continue;
            }
        };

        // Un serveur injoignable ne doit pas bloquer tout le tirage local.
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            client.random_songs(genre.as_deref(), limit),
        )
        .await;

        match result {
            Ok(Ok(songs)) => tracks.extend(
                songs
                    .into_iter()
                    .map(|song| remote_track_view(source.id, &client, song, library.inner())),
            ),
            Ok(Err(error)) => {
                log::warn!("tirage distant impossible (source {}) : {error}", source.id);
            }
            Err(_) => {
                log::warn!("tirage distant expiré (source {})", source.id);
            }
        }
    }

    shuffle(&mut tracks);
    tracks.truncate(limit as usize);
    Ok(tracks)
}

#[tauri::command]
pub async fn library_genres(library: State<'_, Library>) -> Result<Vec<GenreSummary>, AppError> {
    let library = library.inner().clone();
    blocking(move || library.genres()).await
}

fn clean_genre(genre: Option<String>) -> Option<String> {
    genre
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// Mélange de Fisher-Yates avec un générateur xorshift semé par l'horloge.
fn shuffle<T>(items: &mut [T]) {
    let mut seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9_7f4a_7c15)
        | 1;

    for index in (1..items.len()).rev() {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let swap = (seed % (index as u64 + 1)) as usize;
        items.swap(index, swap);
    }
}

#[tauri::command]
pub async fn library_artwork(
    library: State<'_, Library>,
    album_id: String,
    cover_key: Option<String>,
    size: u32,
) -> Result<tauri::ipc::Response, AppError> {
    if let Some((source_id, cover_id)) = cover_key.as_deref().and_then(remote_cover) {
        let bytes = library
            .inner()
            .remote_artwork(source_id, &cover_id, size)
            .await?;
        return Ok(tauri::ipc::Response::new(bytes));
    }

    let library = library.inner().clone();
    let bytes = blocking(move || library.artwork(&album_id, size)).await?;
    Ok(tauri::ipc::Response::new(bytes))
}

/// Décode une clé de pochette distante : `subsonic:<source_id>:<cover_id>`.
fn remote_cover(key: &str) -> Option<(i64, String)> {
    let rest = key.strip_prefix("subsonic:")?;
    let (source, cover) = rest.split_once(':')?;
    Some((source.parse().ok()?, cover.to_string()))
}
