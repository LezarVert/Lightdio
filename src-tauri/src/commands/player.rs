//! Commandes exposées au frontend. Elles ne font que déléguer au lecteur.

use tauri::State;

use crate::error::AppError;
use crate::player::{EngineStatus, Player, PlayerSnapshot, Repeat, Track};

#[tauri::command]
pub async fn player_state(player: State<'_, Player>) -> Result<PlayerSnapshot, AppError> {
    Ok(player.snapshot().await)
}

#[tauri::command]
pub async fn engine_status(player: State<'_, Player>) -> Result<EngineStatus, AppError> {
    Ok(player.engine_status().await)
}

#[tauri::command]
pub async fn engine_set_path(
    player: State<'_, Player>,
    path: Option<String>,
) -> Result<EngineStatus, AppError> {
    player.set_engine_path(path).await
}

#[tauri::command]
pub async fn player_load(
    player: State<'_, Player>,
    tracks: Vec<Track>,
    start_index: usize,
) -> Result<(), AppError> {
    player.load(tracks, start_index).await
}

#[tauri::command]
pub async fn player_queue(player: State<'_, Player>, tracks: Vec<Track>) -> Result<(), AppError> {
    player.append(tracks).await
}

#[tauri::command]
pub async fn player_play_next(
    player: State<'_, Player>,
    tracks: Vec<Track>,
) -> Result<(), AppError> {
    player.insert_next(tracks).await
}

#[tauri::command]
pub async fn player_toggle(player: State<'_, Player>) -> Result<(), AppError> {
    player.toggle().await
}

#[tauri::command]
pub async fn player_seek(player: State<'_, Player>, position_ms: u64) -> Result<(), AppError> {
    player.seek(position_ms).await
}

#[tauri::command]
pub async fn player_next(player: State<'_, Player>) -> Result<(), AppError> {
    player.next().await
}

#[tauri::command]
pub async fn player_prev(player: State<'_, Player>) -> Result<(), AppError> {
    player.previous().await
}

#[tauri::command]
pub async fn player_set_volume(player: State<'_, Player>, volume: u8) -> Result<(), AppError> {
    player.set_volume(volume).await
}

#[tauri::command]
pub async fn player_set_repeat(player: State<'_, Player>, repeat: Repeat) -> Result<(), AppError> {
    player.set_repeat(repeat).await
}

#[tauri::command]
pub async fn player_set_shuffle(player: State<'_, Player>, shuffle: bool) -> Result<(), AppError> {
    player.set_shuffle(shuffle).await
}

#[tauri::command]
pub async fn player_jump(player: State<'_, Player>, index: usize) -> Result<(), AppError> {
    player.jump(index).await
}

#[tauri::command]
pub async fn player_remove(player: State<'_, Player>, index: usize) -> Result<(), AppError> {
    player.remove(index).await
}

#[tauri::command]
pub async fn player_move(
    player: State<'_, Player>,
    from: usize,
    to: usize,
) -> Result<(), AppError> {
    player.move_item(from, to).await
}
