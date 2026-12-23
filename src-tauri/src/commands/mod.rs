pub mod cache;
pub mod library;
pub mod player;
pub mod playlists;
pub mod sources;

use crate::error::AppError;

/// Exécute un travail bloquant (SQLite, disque) hors du thread de l'interface.
pub(crate) async fn blocking<T, F>(work: F) -> Result<T, AppError>
where
    F: FnOnce() -> Result<T, AppError> + Send + 'static,
    T: Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| AppError::Invalid(format!("tâche interrompue : {error}")))?
}
