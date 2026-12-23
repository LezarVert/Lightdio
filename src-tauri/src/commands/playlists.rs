//! Commandes des playlists locales.

use tauri::State;

use super::blocking;
use crate::error::AppError;
use crate::library::{Library, PlaylistDetail, PlaylistSummary, PlaylistTrackInput};

#[tauri::command]
pub async fn playlist_list(library: State<'_, Library>) -> Result<Vec<PlaylistSummary>, AppError> {
    let library = library.inner().clone();
    blocking(move || library.playlists()).await
}

#[tauri::command]
pub async fn playlist_create(
    library: State<'_, Library>,
    name: String,
) -> Result<PlaylistSummary, AppError> {
    let library = library.inner().clone();
    blocking(move || library.playlist_create(&name)).await
}

#[tauri::command]
pub async fn playlist_rename(
    library: State<'_, Library>,
    id: String,
    name: String,
) -> Result<(), AppError> {
    let library = library.inner().clone();
    blocking(move || library.playlist_rename(&id, &name)).await
}

#[tauri::command]
pub async fn playlist_delete(library: State<'_, Library>, id: String) -> Result<(), AppError> {
    let library = library.inner().clone();
    blocking(move || library.playlist_delete(&id)).await
}

#[tauri::command]
pub async fn playlist_detail(
    library: State<'_, Library>,
    id: String,
) -> Result<PlaylistDetail, AppError> {
    let library = library.inner().clone();
    blocking(move || library.playlist_detail(&id)).await
}

#[tauri::command]
pub async fn playlist_add_tracks(
    library: State<'_, Library>,
    id: String,
    tracks: Vec<PlaylistTrackInput>,
) -> Result<PlaylistDetail, AppError> {
    let library = library.inner().clone();
    blocking(move || library.playlist_add_tracks(&id, &tracks)).await
}

#[tauri::command]
pub async fn playlist_remove(
    library: State<'_, Library>,
    id: String,
    index: u32,
) -> Result<PlaylistDetail, AppError> {
    let library = library.inner().clone();
    blocking(move || library.playlist_remove(&id, index)).await
}

#[tauri::command]
pub async fn playlist_move(
    library: State<'_, Library>,
    id: String,
    from: u32,
    to: u32,
) -> Result<PlaylistDetail, AppError> {
    let library = library.inner().clone();
    blocking(move || library.playlist_move(&id, from, to)).await
}
