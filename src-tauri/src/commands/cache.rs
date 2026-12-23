//! Cache de streaming : consultation, lecture hors-ligne et purge.

use tauri::State;

use super::blocking;
use crate::error::AppError;
use crate::library::{CacheStats, Library, TrackSummary};

#[tauri::command]
pub async fn cache_stats(library: State<'_, Library>) -> Result<CacheStats, AppError> {
    let library = library.inner().clone();
    blocking(move || library.cache_stats()).await
}

#[tauri::command]
pub async fn cache_clear(library: State<'_, Library>) -> Result<(), AppError> {
    let library = library.inner().clone();
    blocking(move || library.cache_clear()).await
}

/// Morceaux distants déjà écoutés, donc lisibles sans réseau.
#[tauri::command]
pub async fn library_offline(
    library: State<'_, Library>,
    limit: u32,
) -> Result<Vec<TrackSummary>, AppError> {
    let library = library.inner().clone();
    blocking(move || library.offline_tracks(limit)).await
}
