//! Gestion des sources distantes (Navidrome / Subsonic).

use serde::{Deserialize, Serialize};
use tauri::State;

use super::blocking;
use crate::error::AppError;
use crate::library::{
    AlbumDetail, AlbumSummary, ArtistSummary, CatalogSummary, Library, SourceSummary, TrackSummary,
};
use crate::providers::subsonic::{RemoteAlbum, RemoteArtist, RemoteSong, SubsonicClient};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceInput {
    pub label: String,
    pub url: String,
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PingResult {
    pub ok: bool,
    pub message: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistAlbums {
    pub artist: ArtistSummary,
    pub albums: Vec<AlbumSummary>,
}

fn album_view(source_id: i64, album: RemoteAlbum) -> AlbumSummary {
    AlbumSummary {
        id: album.id,
        title: album.name,
        artist: album.artist,
        artist_id: album.artist_id,
        year: album.year,
        cover_key: album
            .cover_art
            .map(|cover| format!("subsonic:{source_id}:{cover}")),
        track_count: album.song_count,
        duration_ms: album.duration.saturating_mul(1_000),
        source_id: Some(source_id),
        remote: true,
    }
}

fn artist_view(source_id: i64, artist: RemoteArtist) -> ArtistSummary {
    ArtistSummary {
        id: artist.id,
        name: artist.name,
        album_count: artist.album_count,
        track_count: 0,
        source_id: Some(source_id),
        remote: true,
    }
}

pub(crate) fn remote_track_view(
    source_id: i64,
    client: &SubsonicClient,
    song: RemoteSong,
    library: &Library,
) -> TrackSummary {
    let cached = library.is_cached(source_id, &song.id);

    TrackSummary {
        // L'URL réseau reste la référence : le lecteur substitue la copie
        // locale quand elle existe, ce qui permet de retomber sur le flux si
        // le cache a été vidé.
        uri: client.stream_url(&song.id),
        id: song.id.clone(),
        title: song.title,
        artist: song.artist,
        album: song.album,
        album_id: song.album_id,
        artist_id: song.artist_id,
        cover_key: song
            .cover_art
            .map(|cover| format!("subsonic:{source_id}:{cover}")),
        disc: song.disc_number.max(1),
        position: song.track,
        duration_ms: song.duration.saturating_mul(1_000),
        source_id: Some(source_id),
        remote_id: Some(song.id),
        remote: true,
        cached,
    }
}

#[tauri::command]
pub async fn source_list(library: State<'_, Library>) -> Result<Vec<SourceSummary>, AppError> {
    let library = library.inner().clone();
    blocking(move || library.sources()).await
}

/// Ajoute un serveur après avoir vérifié qu'il répond et que les identifiants
/// sont acceptés.
#[tauri::command]
pub async fn source_add(
    library: State<'_, Library>,
    input: SourceInput,
) -> Result<Vec<SourceSummary>, AppError> {
    let client = SubsonicClient::new(&input.url, &input.username, &input.password)?;
    client.ping().await?;

    let library = library.inner().clone();
    let added = library.clone();
    let id = blocking(move || {
        added.add_subsonic(&input.label, &input.url, &input.username, &input.password)
    })
    .await?;

    if let Err(error) = sync_catalog(&library, id).await {
        let cleanup = library.clone();
        let _ = blocking(move || cleanup.remove_source(id)).await;
        return Err(AppError::Provider(format!(
            "synchronisation du catalogue impossible : {error}"
        )));
    }

    let result = library.clone();
    blocking(move || result.sources()).await
}

/// Recharge les albums et artistes d'un serveur dans le catalogue local.
#[tauri::command]
pub async fn source_sync(library: State<'_, Library>, id: i64) -> Result<CatalogSummary, AppError> {
    sync_catalog(library.inner(), id).await
}

pub(crate) async fn sync_catalog(library: &Library, id: i64) -> Result<CatalogSummary, AppError> {
    let reader = library.clone();
    let source = blocking(move || reader.subsonic_source(id)).await?;
    let client = SubsonicClient::new(&source.base_url, &source.username, &source.secret)?;
    let albums = client.all_albums().await?;

    let writer = library.clone();
    blocking(move || writer.replace_remote_catalog(id, &albums)).await
}

#[tauri::command]
pub async fn source_test(library: State<'_, Library>, id: i64) -> Result<PingResult, AppError> {
    let library = library.inner().clone();
    let source = blocking(move || library.subsonic_source(id)).await?;

    Ok(check_credentials(&source.base_url, &source.username, &source.secret).await)
}

/// Vérifie des identifiants saisis sans enregistrer le serveur.
#[tauri::command]
pub async fn source_check(input: SourceInput) -> Result<PingResult, AppError> {
    Ok(check_credentials(&input.url, &input.username, &input.password).await)
}

async fn check_credentials(url: &str, username: &str, password: &str) -> PingResult {
    let client = match SubsonicClient::new(url, username, password) {
        Ok(client) => client,
        Err(error) => {
            return PingResult {
                ok: false,
                message: error.to_string(),
            };
        }
    };

    match client.ping().await {
        Ok(()) => PingResult {
            ok: true,
            message: "Connexion réussie".to_string(),
        },
        Err(error) => PingResult {
            ok: false,
            message: error.to_string(),
        },
    }
}

#[tauri::command]
pub async fn source_remove(
    library: State<'_, Library>,
    id: i64,
) -> Result<Vec<SourceSummary>, AppError> {
    let library = library.inner().clone();
    blocking(move || {
        library.remove_source(id)?;
        library.sources()
    })
    .await
}

async fn client_for(library: &Library, id: i64) -> Result<SubsonicClient, AppError> {
    let library = library.clone();
    let source = blocking(move || library.subsonic_source(id)).await?;
    SubsonicClient::new(&source.base_url, &source.username, &source.secret).map_err(Into::into)
}

#[tauri::command]
pub async fn source_artists(
    library: State<'_, Library>,
    id: i64,
) -> Result<Vec<ArtistSummary>, AppError> {
    let client = client_for(library.inner(), id).await?;
    let artists = client.artists().await?;
    Ok(artists
        .into_iter()
        .map(|artist| artist_view(id, artist))
        .collect())
}

#[tauri::command]
pub async fn source_artist(
    library: State<'_, Library>,
    id: i64,
    artist_id: String,
) -> Result<ArtistAlbums, AppError> {
    let client = client_for(library.inner(), id).await?;
    let detail = client.artist(&artist_id).await?;

    Ok(ArtistAlbums {
        artist: artist_view(id, detail.artist),
        albums: detail
            .albums
            .into_iter()
            .map(|album| album_view(id, album))
            .collect(),
    })
}

#[tauri::command]
pub async fn source_album(
    library: State<'_, Library>,
    id: i64,
    album_id: String,
) -> Result<AlbumDetail, AppError> {
    let client = client_for(library.inner(), id).await?;
    let detail = client.album(&album_id).await?;
    let library = library.inner().clone();

    let tracks: Vec<TrackSummary> = detail
        .songs
        .into_iter()
        .map(|song| remote_track_view(id, &client, song, &library))
        .collect();
    let mut album = album_view(id, detail.album);
    album.track_count = tracks.len() as u32;
    if album.duration_ms == 0 {
        album.duration_ms = tracks.iter().map(|track| track.duration_ms).sum();
    }

    Ok(AlbumDetail { album, tracks })
}
