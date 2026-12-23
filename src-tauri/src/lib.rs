//! Coquille Tauri de Lightdio : point d'entrée et enregistrement des commandes.

mod artwork;
mod commands;
mod config;
mod error;
mod library;
mod player;
mod providers;
mod secrets;
mod stream_cache;

use config::{Paths, Settings};
use library::Library;
use player::Player;
use tauri::Manager;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

/// Version de l'application, définie dans `Cargo.toml`.
#[tauri::command]
fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state != ShortcutState::Pressed {
                        return;
                    }

                    let player = app.state::<Player>().inner().clone();
                    if shortcut.matches(Modifiers::empty(), Code::MediaPlayPause) {
                        tauri::async_runtime::spawn(async move {
                            let _ = player.toggle().await;
                        });
                    } else if shortcut.matches(Modifiers::empty(), Code::MediaTrackNext) {
                        tauri::async_runtime::spawn(async move {
                            let _ = player.next().await;
                        });
                    } else if shortcut.matches(Modifiers::empty(), Code::MediaTrackPrevious) {
                        tauri::async_runtime::spawn(async move {
                            let _ = player.previous().await;
                        });
                    }
                })
                .build(),
        )
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Debug)
                        .build(),
                )?;
            }

            let paths = Paths::resolve(app.handle())?;
            let settings = Settings::read(&paths.settings);
            let engine_path = settings.mpv_path.map(std::path::PathBuf::from);
            let library = Library::open(app.handle(), &paths)?;

            // L'historique d'écoute est écrit hors du chemin critique du lecteur.
            let (history_tx, mut history_rx) = tokio::sync::mpsc::unbounded_channel::<String>();
            let history_library = library.clone();
            tauri::async_runtime::spawn(async move {
                while let Some(track_id) = history_rx.recv().await {
                    let library = history_library.clone();
                    let _ = tauri::async_runtime::spawn_blocking(move || {
                        library.record_play(&track_id)
                    })
                    .await;
                }
            });

            let cache = library.stream_cache();
            let startup_catalog = library.clone();
            app.manage(library.clone());

            let player = Player::new(
                app.handle().clone(),
                paths.session.clone(),
                paths.settings.clone(),
                engine_path,
                history_tx,
                cache,
                library,
            );
            player.init_media();
            app.manage(player);

            // Importe le catalogue des serveurs ajoutés avant l'arrivée des
            // métadonnées distantes, sans bloquer le démarrage.
            tauri::async_runtime::spawn(async move {
                let migrator = startup_catalog.clone();
                let _ =
                    tauri::async_runtime::spawn_blocking(move || migrator.migrate_secrets()).await;

                let reader = startup_catalog.clone();
                let sources =
                    tauri::async_runtime::spawn_blocking(move || reader.sources_without_catalog())
                        .await;

                let Ok(Ok(sources)) = sources else {
                    return;
                };

                for source in sources {
                    match commands::sources::sync_catalog(&startup_catalog, source.id).await {
                        Ok(summary) => {
                            log::info!(
                                "catalogue distant synchronisé : {} albums, {} artistes",
                                summary.albums,
                                summary.artists
                            );
                            startup_catalog.notify_changed();
                        }
                        Err(error) => {
                            log::warn!("synchronisation du catalogue distant impossible : {error}");
                        }
                    }
                }
            });

            for shortcut in [
                Shortcut::new(None, Code::MediaPlayPause),
                Shortcut::new(None, Code::MediaTrackNext),
                Shortcut::new(None, Code::MediaTrackPrevious),
            ] {
                if let Err(error) = app.global_shortcut().register(shortcut) {
                    log::warn!("raccourci média indisponible ({shortcut:?}) : {error}");
                }
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_version,
            commands::player::player_state,
            commands::player::engine_status,
            commands::player::engine_set_path,
            commands::player::player_load,
            commands::player::player_queue,
            commands::player::player_play_next,
            commands::player::player_toggle,
            commands::player::player_seek,
            commands::player::player_next,
            commands::player::player_prev,
            commands::player::player_set_volume,
            commands::player::player_set_repeat,
            commands::player::player_set_shuffle,
            commands::player::player_jump,
            commands::player::player_remove,
            commands::player::player_move,
            commands::sources::source_list,
            commands::sources::source_add,
            commands::sources::source_test,
            commands::sources::source_check,
            commands::sources::source_sync,
            commands::sources::source_remove,
            commands::sources::source_artists,
            commands::sources::source_artist,
            commands::sources::source_album,
            commands::playlists::playlist_list,
            commands::playlists::playlist_create,
            commands::playlists::playlist_rename,
            commands::playlists::playlist_delete,
            commands::playlists::playlist_detail,
            commands::playlists::playlist_add_tracks,
            commands::playlists::playlist_remove,
            commands::playlists::playlist_move,
            commands::library::library_add_root,
            commands::library::library_scan,
            commands::library::library_albums,
            commands::library::library_album,
            commands::library::library_artist_albums,
            commands::library::library_artists,
            commands::library::library_source_artists,
            commands::library::library_search,
            commands::library::library_stats,
            commands::library::library_recent,
            commands::library::library_random_albums,
            commands::library::library_random_tracks,
            commands::library::library_genres,
            commands::library::library_artwork,
            commands::cache::cache_stats,
            commands::cache::cache_clear,
            commands::cache::library_offline,
        ])
        .build(tauri::generate_context!())
        .expect("échec de l'initialisation de Lightdio");

    app.run(|handle, event| {
        if let tauri::RunEvent::Exit = event
            && let Some(player) = handle.try_state::<Player>()
        {
            tauri::async_runtime::block_on(player.shutdown());
        }
    });
}
