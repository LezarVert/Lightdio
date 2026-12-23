//! Lecteur : orchestration entre mpv, l'état applicatif et l'interface.

mod ipc;
mod queue;
mod state;
mod supervisor;

pub use queue::Track;
pub use state::{PlayerState, Repeat, Status};

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
    SeekDirection,
};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::{Mutex, RwLock, mpsc};

use crate::config::Settings;
use crate::error::AppError;
use crate::library::{Library, offline::CacheEntry};
use crate::stream_cache::{Stored, StreamCache};
use ipc::{MpvClient, MpvEvent};
use supervisor::Engine;

/// Fréquence maximale des mises à jour de position envoyées à l'UI.
const POSITION_INTERVAL: Duration = Duration::from_millis(250);
const RESTART_DELAY: Duration = Duration::from_secs(1);
const MAX_RESTARTS: usize = 3;
/// Fréquence d'écriture de la position dans la session (le reste est écrit
/// immédiatement sur changement structurel).
const SESSION_INTERVAL: Duration = Duration::from_secs(5);
/// Fréquence de rafraîchissement de la position MPRIS (le backend `dbus` de
/// souvlaki traite environ un événement par seconde : rester en dessous).
const MEDIA_POSITION_INTERVAL: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSnapshot {
    #[serde(flatten)]
    pub state: PlayerState,
    pub track: Option<Track>,
    pub queue: Vec<Track>,
    pub index: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub available: bool,
    /// Chemin choisi par l'utilisateur dans les réglages.
    pub configured: Option<String>,
    /// Binaire réellement retenu (réglage, sidecar ou `PATH`).
    pub resolved: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Session {
    queue: Vec<Track>,
    /// Ordre d'origine quand le shuffle est actif (permet de le désactiver
    /// après un redémarrage).
    #[serde(default)]
    original: Option<Vec<Track>>,
    index: usize,
    position_ms: u64,
    duration_ms: u64,
    #[serde(default = "default_volume")]
    volume: u8,
    #[serde(default)]
    repeat: Repeat,
    #[serde(default)]
    shuffle: bool,
}

fn default_volume() -> u8 {
    70
}

impl Default for Session {
    fn default() -> Self {
        Self {
            queue: Vec::new(),
            original: None,
            index: 0,
            position_ms: 0,
            duration_ms: 0,
            volume: default_volume(),
            repeat: Repeat::Off,
            shuffle: false,
        }
    }
}

impl Session {
    fn read(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }
}

#[derive(Clone)]
pub struct Player {
    inner: Arc<Inner>,
}

/// Dernier état réellement transmis à MPRIS. Le backend `dbus` de souvlaki
/// traite environ un événement par seconde : on n'envoie donc que les
/// changements utiles (et la position toutes les 5 s) pour éviter tout retard.
struct MediaSent {
    track_id: Option<String>,
    status: Status,
    volume: u8,
    position_ms: u64,
    at: Instant,
}

#[derive(Default)]
struct MediaState {
    controls: Option<MediaControls>,
    sent: Option<MediaSent>,
}

struct Inner {
    app: AppHandle,
    state: RwLock<PlayerState>,
    queue: RwLock<queue::Queue>,
    engine: Mutex<Option<Engine>>,
    starting: Mutex<()>,
    index: AtomicUsize,
    restarts: AtomicUsize,
    /// Dernier état `pause` réellement rapporté par mpv (les événements peuvent
    /// arriver pendant le chargement, avant que l'état applicatif ne soit prêt).
    paused: AtomicBool,
    /// Vrai pendant la reconstruction de la playlist mpv : l'arrêt volontaire
    /// du moteur ne doit pas être interprété comme une fin de lecture.
    rebuilding: AtomicBool,
    session: PathBuf,
    settings: PathBuf,
    engine_path: RwLock<Option<PathBuf>>,
    last_persist: AtomicU64,
    media: std::sync::Mutex<MediaState>,
    history: mpsc::UnboundedSender<String>,
    cache: StreamCache,
    library: Library,
}

impl Player {
    pub fn new(
        app: AppHandle,
        session: PathBuf,
        settings: PathBuf,
        engine_path: Option<PathBuf>,
        history: mpsc::UnboundedSender<String>,
        cache: StreamCache,
        library: Library,
    ) -> Self {
        let saved = Session::read(&session);

        let mut state = PlayerState::new(saved.volume);
        state.set_repeat(saved.repeat);
        state.set_shuffle(saved.shuffle);

        let mut queue = queue::Queue::default();
        queue.restore(saved.queue, saved.original);
        let index = queue.clamp_index(saved.index);
        let track = queue.get(index).cloned();

        if let Some(track) = &track {
            state.begin_load(Some(track.id.clone()));
            let duration = track.duration_ms.unwrap_or(saved.duration_ms);
            state.restore(saved.position_ms, duration);
        }

        Self {
            inner: Arc::new(Inner {
                app,
                state: RwLock::new(state),
                queue: RwLock::new(queue),
                engine: Mutex::new(None),
                starting: Mutex::new(()),
                index: AtomicUsize::new(index),
                restarts: AtomicUsize::new(0),
                paused: AtomicBool::new(true),
                rebuilding: AtomicBool::new(false),
                session,
                settings,
                engine_path: RwLock::new(engine_path),
                last_persist: AtomicU64::new(0),
                media: std::sync::Mutex::new(MediaState::default()),
                history,
                cache,
                library,
            }),
        }
    }

    /// Expose le lecteur aux contrôles média du système (MPRIS sous Linux,
    /// SMTC sous Windows) et branche leurs commandes sur le moteur.
    pub fn init_media(&self) {
        #[cfg(windows)]
        let hwnd = match self
            .inner
            .app
            .get_webview_window("main")
            .and_then(|window| window.hwnd().ok())
        {
            Some(hwnd) => Some(hwnd.0),
            None => {
                log::warn!(
                    "contrôles média Windows indisponibles : fenêtre principale introuvable"
                );
                return;
            }
        };
        #[cfg(not(windows))]
        let hwnd = None;

        let config = PlatformConfig {
            display_name: "Lightdio",
            dbus_name: "lightdio",
            hwnd,
        };

        let mut controls = match MediaControls::new(config) {
            Ok(controls) => controls,
            Err(error) => {
                log::warn!("contrôles média indisponibles : {error}");
                return;
            }
        };

        let player = self.clone();
        if let Err(error) = controls.attach(move |event| player.on_media_event(event)) {
            log::warn!("attachement des contrôles média impossible : {error}");
            return;
        }

        if let Ok(mut slot) = self.inner.media.lock() {
            slot.controls = Some(controls);
            slot.sent = None;
        }
        self.sync_media();
    }

    pub async fn engine_status(&self) -> EngineStatus {
        let configured = self.inner.engine_path.read().await.clone();
        let running = self.inner.engine.lock().await.is_some();
        let resolved = supervisor::resolve_mpv(configured.as_deref());

        EngineStatus {
            available: running || resolved.is_some(),
            configured: configured.map(|path| path.to_string_lossy().into_owned()),
            resolved: resolved.map(|path| path.to_string_lossy().into_owned()),
        }
    }

    /// Enregistre un chemin mpv choisi manuellement. `None` revient à la
    /// résolution automatique (sidecar puis `PATH`).
    pub async fn set_engine_path(&self, path: Option<String>) -> Result<EngineStatus, AppError> {
        let normalized = path
            .map(|path| path.trim().to_string())
            .filter(|path| !path.is_empty());

        if let Some(path) = &normalized {
            let candidate = PathBuf::from(path);
            if !candidate.is_file() {
                return Err(AppError::Invalid(format!("fichier introuvable : {path}")));
            }
        }

        *self.inner.engine_path.write().await = normalized.clone().map(PathBuf::from);
        Settings {
            mpv_path: normalized,
        }
        .write(&self.inner.settings)?;

        Ok(self.engine_status().await)
    }

    /// État complet, y compris le morceau courant : l'UI peut se resynchroniser
    /// après un rechargement sans dépendre d'un événement déjà passé.
    pub async fn snapshot(&self) -> PlayerSnapshot {
        let state = { self.inner.state.read().await.clone() };
        let queue = self.inner.queue.read().await;
        let index = self.inner.index.load(Ordering::Relaxed);
        let track = queue.get(index).cloned();
        let items = queue.items().to_vec();
        drop(queue);

        PlayerSnapshot {
            state,
            track,
            queue: items,
            index,
        }
    }

    /// Remplace la file et démarre la lecture à `start_index`.
    pub async fn load(&self, tracks: Vec<Track>, start_index: usize) -> Result<(), AppError> {
        if tracks.is_empty() {
            return Err(AppError::Invalid("aucun morceau à lire".to_string()));
        }

        let client = self.ensure_engine().await?;

        let index = {
            let mut queue = self.inner.queue.write().await;
            queue.replace(tracks);
            queue.clamp_index(start_index)
        };
        self.inner.index.store(index, Ordering::Relaxed);

        let items: Vec<Track> = {
            let queue = self.inner.queue.read().await;
            queue.items().to_vec()
        };
        let track = items.get(index).cloned();

        {
            let mut state = self.inner.state.write().await;
            state.begin_load(track.as_ref().map(|track| track.id.clone()));
            let snapshot = state.clone();
            drop(state);
            self.emit_state(&snapshot);
        }

        self.fill_playlist(&client, &items, index, 0, false).await?;

        self.emit_track();
        self.emit_queue();
        self.persist();
        Ok(())
    }

    /// Ajoute des morceaux en fin de file. Si la file était vide, la lecture démarre.
    pub async fn append(&self, tracks: Vec<Track>) -> Result<(), AppError> {
        if tracks.is_empty() {
            return Err(AppError::Invalid("aucun morceau à ajouter".to_string()));
        }

        let client = self.ensure_engine().await?;
        let mpv_count = client
            .command("get_property", vec![json!("playlist-count")])
            .await?
            .as_u64()
            .unwrap_or(0);

        let (start, was_empty) = {
            let mut queue = self.inner.queue.write().await;
            let was_empty = queue.is_empty();
            (queue.append(tracks), was_empty)
        };

        if mpv_count == 0 {
            // mpv vient de démarrer (ou la session a été restaurée sans moteur) :
            // il faut charger toute la file, pas seulement les nouveaux morceaux.
            let items: Vec<Track> = {
                let queue = self.inner.queue.read().await;
                queue.items().to_vec()
            };
            let index = if was_empty {
                self.inner.index.store(0, Ordering::Relaxed);
                0
            } else {
                self.inner
                    .index
                    .load(Ordering::Relaxed)
                    .min(items.len().saturating_sub(1))
            };
            let (position, _) = {
                let state = self.inner.state.read().await;
                (state.position_ms, state.status)
            };

            let snapshot = {
                let mut state = self.inner.state.write().await;
                if was_empty {
                    state.begin_load(items.first().map(|track| track.id.clone()));
                } else {
                    state.set_track(items.get(index).map(|track| track.id.clone()));
                }
                state.clone()
            };
            self.emit_state(&snapshot);

            self.fill_playlist(&client, &items, index, position, !was_empty)
                .await?;
        } else {
            let added: Vec<Track> = {
                let queue = self.inner.queue.read().await;
                queue.items()[start..].to_vec()
            };
            for track in &added {
                client
                    .command(
                        "loadfile",
                        vec![json!(self.inner.playback_uri(track)), json!("append")],
                    )
                    .await?;
            }
        }

        self.emit_track();
        self.emit_queue();
        self.persist();
        Ok(())
    }

    /// Insère des morceaux juste après le morceau courant.
    pub async fn insert_next(&self, tracks: Vec<Track>) -> Result<(), AppError> {
        if tracks.is_empty() {
            return Err(AppError::Invalid("aucun morceau à insérer".to_string()));
        }

        let client = self.ensure_engine().await?;
        let mpv_count = client
            .command("get_property", vec![json!("playlist-count")])
            .await?
            .as_u64()
            .unwrap_or(0);

        let (index, was_empty) = {
            let queue = self.inner.queue.read().await;
            (
                self.inner.index.load(Ordering::Relaxed).min(queue.len()),
                queue.is_empty(),
            )
        };

        if was_empty {
            return self.append(tracks).await;
        }

        if mpv_count == 0 {
            // File restaurée mais mpv pas encore chargé : on reconstruit tout.
            {
                let mut queue = self.inner.queue.write().await;
                queue.insert(index + 1, tracks);
            }
            let items: Vec<Track> = {
                let queue = self.inner.queue.read().await;
                queue.items().to_vec()
            };
            let current = self
                .inner
                .index
                .load(Ordering::Relaxed)
                .min(items.len().saturating_sub(1));
            let position = {
                let state = self.inner.state.read().await;
                state.position_ms
            };
            self.fill_playlist(&client, &items, current, position, true)
                .await?;
        } else {
            // mpv 0.37 ne connaît pas `loadfile insert-next` : on ajoute en fin
            // de playlist puis on déplace les entrées juste après le morceau courant.
            // On ne touche à la file logique qu'une fois mpv d'accord, pour ne pas
            // la désynchroniser si une commande échoue.
            let before = mpv_count as usize;
            for track in &tracks {
                client
                    .command(
                        "loadfile",
                        vec![json!(self.inner.playback_uri(track)), json!("append")],
                    )
                    .await?;
            }
            wait_for_playlist(&client, before + tracks.len()).await?;
            for offset in 0..tracks.len() {
                client
                    .command(
                        "playlist-move",
                        vec![json!(before + offset), json!(index + 1 + offset)],
                    )
                    .await?;
            }
            let mut queue = self.inner.queue.write().await;
            queue.insert(index + 1, tracks);
        }

        self.emit_track();
        self.emit_queue();
        self.persist();
        Ok(())
    }

    pub async fn toggle(&self) -> Result<(), AppError> {
        let status = self.inner.state.read().await.status;
        log::debug!("bascule lecture/pause depuis {status:?}");
        let client = self.engine_for_playback().await?;

        if matches!(status, Status::Idle | Status::Error) {
            return self.restart_current(&client).await;
        }

        // On force l'état visé plutôt que de « cycler » : un cycle envoyé
        // pendant le chargement peut être refusé par mpv.
        let paused = self.inner.paused.load(Ordering::Relaxed);
        client
            .command("set_property", vec![json!("pause"), json!(!paused)])
            .await?;
        self.persist();
        Ok(())
    }

    /// Plus rien ne joue (fin de file ou erreur) : repart du morceau courant.
    async fn restart_current(&self, client: &MpvClient) -> Result<(), AppError> {
        let (index, track_id) = {
            let queue = self.inner.queue.read().await;
            if queue.is_empty() {
                return Ok(());
            }
            let index = queue.clamp_index(self.inner.index.load(Ordering::Relaxed));
            (index, queue.get(index).map(|track| track.id.clone()))
        };

        client
            .command("set_property", vec![json!("playlist-pos"), json!(index)])
            .await?;
        client
            .command("set_property", vec![json!("pause"), json!(false)])
            .await?;

        let snapshot = {
            let mut state = self.inner.state.write().await;
            state.begin_load(track_id);
            state.clone()
        };
        self.emit_state(&snapshot);
        self.persist();
        Ok(())
    }

    pub async fn seek(&self, position_ms: u64) -> Result<(), AppError> {
        let client = self.engine_for_playback().await?;
        let seconds = position_ms as f64 / 1000.0;
        client
            .command("seek", vec![json!(seconds), json!("absolute")])
            .await?;

        let mut state = self.inner.state.write().await;
        state.set_position(position_ms);
        let snapshot = state.clone();
        drop(state);

        self.emit_position(snapshot.position_ms);
        self.inner.update_media().await;
        self.persist();
        Ok(())
    }

    pub async fn next(&self) -> Result<(), AppError> {
        let client = self.engine_for_playback().await?;
        client
            .command("playlist-next", vec![json!("force")])
            .await?;
        self.persist();
        Ok(())
    }

    pub async fn previous(&self) -> Result<(), AppError> {
        let client = self.engine_for_playback().await?;
        client
            .command("playlist-prev", vec![json!("force")])
            .await?;
        self.persist();
        Ok(())
    }

    pub async fn set_volume(&self, volume: u8) -> Result<(), AppError> {
        let volume = volume.min(100);
        // Ne pas démarrer mpv juste pour un réglage : il sera réappliqué au
        // lancement du moteur (`ensure_engine`).
        if let Some(client) = self.current_client().await {
            client
                .command("set_property", vec![json!("volume"), json!(volume)])
                .await?;
        }

        let mut state = self.inner.state.write().await;
        state.set_volume(volume);
        let snapshot = state.clone();
        drop(state);

        self.emit_state(&snapshot);
        Ok(())
    }

    pub async fn set_repeat(&self, repeat: Repeat) -> Result<(), AppError> {
        // Réglage purement applicatif tant que mpv n'est pas lancé : les
        // propriétés seront appliquées à son démarrage.
        if let Some(client) = self.current_client().await {
            let (playlist, file) = match repeat {
                Repeat::Off => ("no", "no"),
                Repeat::One => ("no", "inf"),
                Repeat::All => ("inf", "no"),
            };
            client
                .command(
                    "set_property",
                    vec![json!("loop-playlist"), json!(playlist)],
                )
                .await?;
            client
                .command("set_property", vec![json!("loop-file"), json!(file)])
                .await?;
        }

        let snapshot = {
            let mut state = self.inner.state.write().await;
            state.set_repeat(repeat);
            state.clone()
        };
        self.emit_state(&snapshot);
        self.persist();
        Ok(())
    }

    /// Active/coupe le shuffle. La playlist mpv est reconstruite dans le nouvel
    /// ordre, ce qui conserve le gapless et évite toute répétition avant la fin.
    pub async fn set_shuffle(&self, shuffle: bool) -> Result<(), AppError> {
        let current = self.inner.index.load(Ordering::Relaxed);
        // Ne jamais tenir le verrou de la file en attendant celui de l'état :
        // `write_session` et le pompage d'événements les prennent dans l'autre sens.
        let (position, paused) = {
            let state = self.inner.state.read().await;
            (state.position_ms, state.status == Status::Paused)
        };
        let (index, items, track_id) = {
            let mut queue = self.inner.queue.write().await;
            let index = queue.set_shuffle(shuffle, current);
            let items = queue.items().to_vec();
            let track_id = queue.get(index).map(|track| track.id.clone());
            (index, items, track_id)
        };
        self.inner.index.store(index, Ordering::Relaxed);

        if !items.is_empty()
            && let Some(client) = self.current_client().await
        {
            self.fill_playlist(&client, &items, index, position, paused)
                .await?;
        }

        let snapshot = {
            let mut state = self.inner.state.write().await;
            state.set_shuffle(shuffle);
            state.set_track(track_id);
            state.clone()
        };
        self.emit_state(&snapshot);
        self.emit_track();
        self.emit_queue();
        self.persist();
        Ok(())
    }

    /// Saute à un index de la file.
    pub async fn jump(&self, index: usize) -> Result<(), AppError> {
        let (target, track_id) = {
            let queue = self.inner.queue.read().await;
            if queue.is_empty() {
                return Err(AppError::Invalid("la file est vide".to_string()));
            }
            let target = queue.clamp_index(index);
            (target, queue.get(target).map(|track| track.id.clone()))
        };

        let client = self.engine_for_playback().await?;
        client
            .command("set_property", vec![json!("playlist-pos"), json!(target)])
            .await?;
        self.inner.index.store(target, Ordering::Relaxed);

        let snapshot = {
            let mut state = self.inner.state.write().await;
            state.set_track(track_id);
            state.set_position(0);
            state.clone()
        };
        self.emit_state(&snapshot);
        self.emit_track();
        self.emit_queue();
        self.persist();
        Ok(())
    }

    /// Retire un morceau de la file.
    pub async fn remove(&self, index: usize) -> Result<(), AppError> {
        let current = self.inner.index.load(Ordering::Relaxed);
        let (position, paused) = {
            let state = self.inner.state.read().await;
            (state.position_ms, state.status == Status::Paused)
        };

        let (items, new_index, changed) = {
            let mut queue = self.inner.queue.write().await;
            if index >= queue.len() {
                return Ok(());
            }

            let current_track = queue.get(current).cloned();
            let removed_current = index == current;
            queue.remove(index);

            if queue.is_empty() {
                (Vec::new(), 0, removed_current)
            } else if removed_current {
                let new_index = index.min(queue.len() - 1);
                (queue.items().to_vec(), new_index, true)
            } else {
                let new_index = current_track
                    .and_then(|track| queue.index_of(&track))
                    .unwrap_or_else(|| current.min(queue.len() - 1));
                (queue.items().to_vec(), new_index, false)
            }
        };
        let (position, paused) = if changed || items.is_empty() {
            (0, false)
        } else {
            (position, paused)
        };

        self.inner.index.store(new_index, Ordering::Relaxed);

        if let Some(client) = self.current_client().await {
            if items.is_empty() {
                clear_playlist(&client).await?;
            } else {
                self.fill_playlist(&client, &items, new_index, position, paused)
                    .await?;
            }
        }

        let snapshot = {
            let mut state = self.inner.state.write().await;
            if items.is_empty() {
                state.go_idle();
                state.set_track(None);
            } else if changed {
                let track_id = items.get(new_index).map(|track| track.id.clone());
                state.set_track(track_id);
                state.set_position(0);
            }
            state.clone()
        };
        self.emit_state(&snapshot);
        self.emit_track();
        self.emit_queue();
        self.persist();
        Ok(())
    }

    /// Déplace un morceau dans la file.
    pub async fn move_item(&self, from: usize, to: usize) -> Result<(), AppError> {
        let (position, paused) = {
            let state = self.inner.state.read().await;
            (state.position_ms, state.status == Status::Paused)
        };
        let (items, new_index) = {
            let mut queue = self.inner.queue.write().await;
            let current = self.inner.index.load(Ordering::Relaxed);
            let current_track = queue.get(current).cloned();
            if queue.move_item(from, to).is_none() {
                return Ok(());
            }
            let new_index = current_track
                .and_then(|track| queue.index_of(&track))
                .unwrap_or_else(|| current.min(queue.len().saturating_sub(1)));
            (queue.items().to_vec(), new_index)
        };

        self.inner.index.store(new_index, Ordering::Relaxed);

        if let Some(client) = self.current_client().await {
            self.fill_playlist(&client, &items, new_index, position, paused)
                .await?;
        }

        self.emit_track();
        self.emit_queue();
        self.persist();
        Ok(())
    }

    pub async fn stop(&self) -> Result<(), AppError> {
        if let Some(client) = self.current_client().await {
            clear_playlist(&client).await?;
        }

        self.inner.index.store(0, Ordering::Relaxed);
        let snapshot = {
            let mut state = self.inner.state.write().await;
            state.go_idle();
            state.set_track(None);
            state.clone()
        };
        self.emit_state(&snapshot);
        let _ = self.inner.app.emit(
            "player://track",
            json!({ "track": null, "index": 0, "length": 0 }),
        );
        self.emit_queue();
        self.persist();
        Ok(())
    }

    fn on_media_event(&self, event: MediaControlEvent) {
        let player = self.clone();
        tauri::async_runtime::spawn(async move {
            let result = match event {
                MediaControlEvent::Play => {
                    let snapshot = player.snapshot().await;
                    if snapshot.state.status != Status::Playing {
                        player.toggle().await
                    } else {
                        Ok(())
                    }
                }
                MediaControlEvent::Pause => {
                    let snapshot = player.snapshot().await;
                    if snapshot.state.status == Status::Playing {
                        player.toggle().await
                    } else {
                        Ok(())
                    }
                }
                MediaControlEvent::Toggle => player.toggle().await,
                MediaControlEvent::Next => player.next().await,
                MediaControlEvent::Previous => player.previous().await,
                MediaControlEvent::Stop => player.stop().await,
                MediaControlEvent::Seek(direction) => {
                    seek_relative(&player, direction, 10_000).await
                }
                MediaControlEvent::SeekBy(direction, duration) => {
                    seek_relative(&player, direction, duration.as_millis() as u64).await
                }
                MediaControlEvent::SetPosition(position) => {
                    player.seek(position.0.as_millis() as u64).await
                }
                MediaControlEvent::SetVolume(volume) => {
                    player
                        .set_volume((volume * 100.0).round().clamp(0.0, 100.0) as u8)
                        .await
                }
                MediaControlEvent::Raise => {
                    if let Some(window) = player.inner.app.get_webview_window("main") {
                        let _ = window.set_focus();
                    }
                    Ok(())
                }
                MediaControlEvent::Quit => {
                    player.inner.app.exit(0);
                    Ok(())
                }
                _ => Ok(()),
            };

            if let Err(error) = result {
                log::warn!("commande média refusée : {error}");
            }
        });
    }

    fn sync_media(&self) {
        let player = self.clone();
        tauri::async_runtime::spawn(async move {
            player.inner.update_media().await;
        });
    }

    pub async fn shutdown(&self) {
        self.write_session().await;
        let mut engine = self.inner.engine.lock().await;
        if let Some(engine) = engine.take() {
            let _ = engine.client.send(vec![json!("quit")]);
            engine.reader.abort();
            let _ = std::fs::remove_file(&engine.socket);
        }
    }

    // --- interne ---------------------------------------------------------

    /// Démarre mpv si besoin et recharge la file restaurée (en pause) quand la
    /// playlist mpv est vide.
    async fn engine_for_playback(&self) -> Result<MpvClient, AppError> {
        let client = self.ensure_engine().await?;
        let count = client
            .command("get_property", vec![json!("playlist-count")])
            .await?;

        let count = count.as_u64().unwrap_or(0);
        log::debug!("mpv : {count} entrée(s) dans la playlist");
        if count == 0 {
            let items: Vec<Track> = {
                let queue = self.inner.queue.read().await;
                queue.items().to_vec()
            };
            log::debug!("rechargement de {} morceau(x) dans mpv", items.len());
            if !items.is_empty() {
                let index = self
                    .inner
                    .index
                    .load(Ordering::Relaxed)
                    .min(items.len() - 1);
                let (position, _) = {
                    let state = self.inner.state.read().await;
                    (state.position_ms, state.status)
                };
                self.fill_playlist(&client, &items, index, position, true)
                    .await?;
            }
        }

        Ok(client)
    }

    async fn fill_playlist(
        &self,
        client: &MpvClient,
        items: &[Track],
        index: usize,
        position_ms: u64,
        paused: bool,
    ) -> Result<(), AppError> {
        // `stop` déclenche `idle-active` : on le neutralise le temps du
        // remplissage pour ne pas faire clignoter l'UI en « arrêté ».
        self.inner.rebuilding.store(true, Ordering::Relaxed);
        let _guard = RebuildGuard(&self.inner.rebuilding);

        clear_playlist(client).await?;
        for track in items {
            client
                .command(
                    "loadfile",
                    vec![json!(self.inner.playback_uri(track)), json!("append")],
                )
                .await?;
        }
        // `loadfile` est asynchrone : la playlist n'est peuplée qu'après l'ouverture.
        wait_for_playlist(client, items.len()).await?;
        log::debug!("playlist mpv peuplée : {} entrée(s)", items.len());

        client
            .command("set_property", vec![json!("pause"), json!(true)])
            .await?;
        client
            .command(
                "set_property",
                vec![json!("playlist-pos"), json!(index.min(items.len() - 1))],
            )
            .await?;
        // Le fichier n'est pas encore ouvert : un `seek` envoyé maintenant est
        // refusé par mpv (« error running command »). On attend `time-pos`.
        wait_for_loaded(client).await?;
        if position_ms > 0 {
            client
                .command(
                    "seek",
                    vec![json!(position_ms as f64 / 1000.0), json!("absolute")],
                )
                .await?;
        }
        client
            .command("set_property", vec![json!("pause"), json!(paused)])
            .await?;
        self.inner.paused.store(paused, Ordering::Relaxed);
        log::debug!("playlist positionnée sur {index} à {position_ms} ms (pause = {paused})");
        Ok(())
    }

    /// Écrit la session sans bloquer l'appelant.
    fn persist(&self) {
        let player = self.clone();
        tokio::spawn(async move {
            player.write_session().await;
        });
    }

    async fn write_session(&self) {
        self.inner.write_session().await;
    }

    fn emit_queue(&self) {
        let inner = Arc::clone(&self.inner);
        tokio::spawn(async move {
            let index = inner.index.load(Ordering::Relaxed);
            let queue = inner.queue.read().await;
            let payload = json!({
                "items": queue.items(),
                "index": index,
            });
            drop(queue);
            let _ = inner.app.emit("player://queue", payload);
        });
    }

    async fn ensure_engine(&self) -> Result<MpvClient, AppError> {
        if let Some(client) = self.current_client().await {
            return Ok(client);
        }

        // Un seul démarrage à la fois.
        let _guard = self.inner.starting.lock().await;
        if let Some(client) = self.current_client().await {
            return Ok(client);
        }

        let configured = self.inner.engine_path.read().await.clone();
        let (engine, events, child) = supervisor::launch(configured.as_deref()).await?;
        let client = engine.client.clone();
        *self.inner.engine.lock().await = Some(engine);

        self.spawn_event_pump(events);
        self.spawn_monitor(child);

        // Réapplique les réglages persistés à chaque (re)démarrage de mpv.
        let (volume, repeat) = {
            let state = self.inner.state.read().await;
            (state.volume, state.repeat)
        };
        client
            .command("set_property", vec![json!("volume"), json!(volume)])
            .await?;
        let (playlist, file) = match repeat {
            Repeat::Off => ("no", "no"),
            Repeat::One => ("no", "inf"),
            Repeat::All => ("inf", "no"),
        };
        client
            .command(
                "set_property",
                vec![json!("loop-playlist"), json!(playlist)],
            )
            .await?;
        client
            .command("set_property", vec![json!("loop-file"), json!(file)])
            .await?;

        Ok(client)
    }

    async fn current_client(&self) -> Option<MpvClient> {
        self.inner
            .engine
            .lock()
            .await
            .as_ref()
            .map(|engine| engine.client.clone())
    }

    fn spawn_event_pump(&self, mut events: mpsc::UnboundedReceiver<MpvEvent>) {
        let inner = Arc::clone(&self.inner);

        tokio::spawn(async move {
            let mut last_position = Instant::now()
                .checked_sub(POSITION_INTERVAL)
                .unwrap_or_else(Instant::now);

            while let Some(event) = events.recv().await {
                inner.handle_event(event, &mut last_position).await;
            }
        });
    }

    fn spawn_monitor(&self, mut child: tokio::process::Child) {
        let player = self.clone();

        tokio::spawn(async move {
            let status = child.wait().await;
            player.on_engine_exit(status).await;
        });
    }

    /// mpv s'est arrêté sans qu'on le demande : on signale et on tente une reprise.
    async fn on_engine_exit(&self, status: std::io::Result<std::process::ExitStatus>) {
        {
            let mut engine = self.inner.engine.lock().await;
            if engine.is_none() {
                // Arrêt volontaire (`shutdown`) : rien à faire.
                return;
            }
            engine.take();
        }

        let message = match status {
            Ok(status) => format!("mpv s'est arrêté ({status})"),
            Err(error) => format!("mpv s'est arrêté : {error}"),
        };
        log::warn!("{message}");

        {
            let mut state = self.inner.state.write().await;
            state.fail(message);
            let snapshot = state.clone();
            drop(state);
            self.emit_state(&snapshot);
        }

        let attempts = self.inner.restarts.fetch_add(1, Ordering::Relaxed);
        if attempts >= MAX_RESTARTS {
            log::error!("mpv : {MAX_RESTARTS} redémarrages épuisés, on arrête d'essayer");
            return;
        }

        let player = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(RESTART_DELAY).await;
            if let Err(error) = player.restart_and_restore().await {
                log::error!("redémarrage de mpv impossible : {error}");
            }
        });
    }

    async fn restart_and_restore(&self) -> Result<(), AppError> {
        let client = self.ensure_engine().await?;

        let items: Vec<Track> = {
            let queue = self.inner.queue.read().await;
            queue.items().to_vec()
        };
        if items.is_empty() {
            return Ok(());
        }

        let index = self
            .inner
            .index
            .load(Ordering::Relaxed)
            .min(items.len() - 1);
        let (position, paused) = {
            let state = self.inner.state.read().await;
            (state.position_ms, state.status == Status::Paused)
        };

        self.fill_playlist(&client, &items, index, position, paused)
            .await?;
        self.emit_queue();
        Ok(())
    }

    fn emit_state(&self, state: &PlayerState) {
        if let Err(error) = self.inner.app.emit("player://state", state) {
            log::debug!("émission player://state impossible : {error}");
        }
        self.sync_media();
    }

    fn emit_position(&self, position_ms: u64) {
        let payload = json!({ "positionMs": position_ms });
        if let Err(error) = self.inner.app.emit("player://position", payload) {
            log::debug!("émission player://position impossible : {error}");
        }
    }

    fn emit_track(&self) {
        self.sync_media();
        // Lecture synchrone volontaire : l'appelant n'a pas besoin d'attendre.
        let inner = Arc::clone(&self.inner);
        tokio::spawn(async move {
            let index = inner.index.load(Ordering::Relaxed);
            let queue = inner.queue.read().await;
            let payload = json!({
                "track": queue.get(index),
                "index": index,
                "length": queue.len(),
            });
            drop(queue);
            let _ = inner.app.emit("player://track", payload);
        });
    }
}

async fn seek_relative(
    player: &Player,
    direction: SeekDirection,
    step_ms: u64,
) -> Result<(), AppError> {
    let snapshot = player.snapshot().await;
    let target = match direction {
        SeekDirection::Forward => snapshot.state.position_ms + step_ms,
        SeekDirection::Backward => snapshot.state.position_ms.saturating_sub(step_ms),
    };
    player.seek(target).await
}

/// Neutralise `idle-active` pendant une reconstruction de playlist.
struct RebuildGuard<'a>(&'a AtomicBool);

impl Drop for RebuildGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
    }
}

/// Vide réellement la playlist mpv.
///
/// `playlist-clear` seul conserve le fichier en cours de lecture : l'ancien
/// morceau continue de jouer et reste en tête de la playlist, ce qui décale
/// ensuite tous les index. Il faut donc arrêter le moteur avant de vider.
async fn clear_playlist(client: &MpvClient) -> Result<(), AppError> {
    client.command("stop", vec![]).await?;
    client.command("playlist-clear", vec![]).await?;
    Ok(())
}

/// Attend que mpv ait réellement ajouté les morceaux à sa playlist.
async fn wait_for_playlist(client: &MpvClient, expected: usize) -> Result<(), AppError> {
    for _ in 0..100 {
        let count = client
            .command("get_property", vec![json!("playlist-count")])
            .await?;
        let count = count.as_u64().unwrap_or(0) as usize;
        if count == expected {
            return Ok(());
        }
        // Plus d'entrées que prévu : un ancien morceau n'a pas été retiré.
        if count > expected {
            return Err(AppError::Mpv(format!(
                "playlist inattendue : {count} entrées au lieu de {expected}"
            )));
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    Err(AppError::Mpv("playlist non chargée".to_string()))
}

/// Attend que le fichier courant soit ouvert (`time-pos` devient numérique).
async fn wait_for_loaded(client: &MpvClient) -> Result<(), AppError> {
    for _ in 0..150 {
        // Tant qu'aucun fichier n'est ouvert, mpv répond « property unavailable » :
        // ce n'est pas une erreur, juste un fichier pas encore prêt.
        if let Ok(position) = client
            .command("get_property", vec![json!("time-pos")])
            .await
            && position.is_number()
        {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    Err(AppError::Mpv("fichier non chargé".to_string()))
}

impl Inner {
    /// Utilise la copie locale d'un morceau distant quand elle existe.
    fn playback_uri(&self, track: &Track) -> String {
        if let (Some(source_id), Some(remote_id)) = (track.source_id, track.remote_id.as_deref())
            && let Some(uri) = self.cache.local_uri(source_id, remote_id)
        {
            return uri;
        }
        track.uri.clone()
    }

    /// Télécharge en arrière-plan le morceau distant qui vient de démarrer.
    /// L'écoute n'en dépend jamais : en cas d'échec, le flux réseau continue.
    fn cache_track(&self, track: Track) {
        let (Some(source_id), Some(remote_id)) = (track.source_id, track.remote_id.clone()) else {
            return;
        };
        if !(track.uri.starts_with("http://") || track.uri.starts_with("https://")) {
            return;
        }

        let cache = self.cache.clone();
        let library = self.library.clone();
        let app = self.app.clone();

        tokio::spawn(async move {
            match cache.store(source_id, &remote_id, &track.uri).await {
                Ok(Stored::Ready(size)) => {
                    let entry = CacheEntry {
                        source_id,
                        track_id: remote_id.clone(),
                        title: track.title.clone(),
                        artist: track.artist.clone(),
                        album: track.album.clone(),
                        album_id: track.album_id.clone(),
                        artist_id: track.artist_id.clone(),
                        cover_key: track.cover_key.clone(),
                        duration_ms: track.duration_ms.unwrap_or(0),
                        size,
                    };

                    let index = library.clone();
                    match tauri::async_runtime::spawn_blocking(move || index.record_cached(&entry))
                        .await
                    {
                        Ok(Ok(())) => {}
                        Ok(Err(error)) => {
                            log::warn!("cache hors-ligne : index non écrit ({error})");
                        }
                        Err(error) => {
                            log::warn!("cache hors-ligne : tâche interrompue ({error})");
                        }
                    }

                    let _ = app.emit(
                        "cache://cached",
                        json!({ "sourceId": source_id, "trackId": remote_id }),
                    );
                }
                Ok(Stored::Busy) => {}
                Err(error) => {
                    log::warn!(
                        "cache hors-ligne impossible pour « {} » : {error}",
                        track.title
                    );
                }
            }
        });
    }

    /// Diffuse un état à l'UI et aux contrôles média système. MPRIS ne doit pas
    /// dépendre d'une commande de l'UI : mpv change aussi l'état tout seul
    /// (fin de morceau, pause, passage au suivant).
    async fn publish_state(&self, state: &PlayerState) {
        let _ = self.app.emit("player://state", state);
        self.update_media().await;
    }

    async fn update_media(&self) {
        let (state, track) = {
            let state = { self.state.read().await.clone() };
            let queue = self.queue.read().await;
            let track = queue.get(self.index.load(Ordering::Relaxed)).cloned();
            (state, track)
        };

        let Ok(mut slot) = self.media.lock() else {
            return;
        };
        let MediaState { controls, sent } = &mut *slot;
        let Some(controls) = controls.as_mut() else {
            return;
        };

        let track_id = track.as_ref().map(|track| track.id.clone());
        let now = Instant::now();
        let metadata_due = sent.as_ref().is_none_or(|sent| sent.track_id != track_id);
        let status_due = sent.as_ref().is_none_or(|sent| sent.status != state.status);
        let volume_due = sent.as_ref().is_none_or(|sent| sent.volume != state.volume);
        let position_due = sent.as_ref().is_none_or(|sent| {
            sent.at.elapsed() >= MEDIA_POSITION_INTERVAL
                || sent.position_ms.abs_diff(state.position_ms) >= 2_500
        });

        if !(metadata_due || status_due || volume_due || position_due) {
            return;
        }

        let duration = track
            .as_ref()
            .and_then(|track| track.duration_ms)
            .or((state.duration_ms > 0).then_some(state.duration_ms))
            .map(Duration::from_millis);

        if metadata_due {
            let metadata = MediaMetadata {
                title: track.as_ref().map(|track| track.title.as_str()),
                artist: track.as_ref().and_then(|track| track.artist.as_deref()),
                album: None,
                cover_url: None,
                duration,
            };
            if let Err(error) = controls.set_metadata(metadata) {
                log::warn!("MPRIS : métadonnées refusées ({error})");
            }
        }

        if status_due || position_due {
            let progress = Some(MediaPosition(Duration::from_millis(state.position_ms)));
            let playback = match state.status {
                Status::Playing => MediaPlayback::Playing { progress },
                Status::Paused => MediaPlayback::Paused { progress },
                _ => MediaPlayback::Stopped,
            };
            log::debug!(
                "MPRIS : {:?} @ {} ms, volume {}",
                state.status,
                state.position_ms,
                state.volume
            );
            if let Err(error) = controls.set_playback(playback) {
                log::warn!("MPRIS : état de lecture refusé ({error})");
            }
        }

        #[cfg(target_os = "linux")]
        if volume_due && let Err(error) = controls.set_volume(state.volume as f64 / 100.0) {
            log::warn!("MPRIS : volume refusé ({error})");
        }

        *sent = Some(MediaSent {
            track_id,
            status: state.status,
            volume: state.volume,
            position_ms: state.position_ms,
            at: now,
        });
    }

    async fn write_session(&self) {
        // Ne jamais tenir les deux verrous à la fois : `remove`, `move_item` et
        // `set_shuffle` prennent l'état puis la file, on fait pareil ici.
        let (queue, original, index) = {
            let queue = self.queue.read().await;
            (
                queue.items().to_vec(),
                queue.original().cloned(),
                self.index.load(Ordering::Relaxed),
            )
        };
        let session = {
            let state = self.state.read().await;
            Session {
                queue,
                original,
                index,
                position_ms: state.position_ms,
                duration_ms: state.duration_ms,
                volume: state.volume,
                repeat: state.repeat,
                shuffle: state.shuffle,
            }
        };

        if let Ok(raw) = serde_json::to_string(&session)
            && let Err(error) = std::fs::write(&self.session, raw)
        {
            log::debug!("écriture de la session impossible : {error}");
        }
    }

    async fn persist_position(&self) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis() as u64)
            .unwrap_or(0);
        let previous = self.last_persist.load(Ordering::Relaxed);
        if now.saturating_sub(previous) >= SESSION_INTERVAL.as_millis() as u64 {
            self.last_persist.store(now, Ordering::Relaxed);
            self.write_session().await;
        }
    }

    async fn handle_event(self: &Arc<Self>, event: MpvEvent, last_position: &mut Instant) {
        match event {
            MpvEvent::Property { name, data } => {
                self.on_property(&name, data, last_position).await;
            }
            MpvEvent::Event { name, data } => {
                self.on_named_event(&name, &data).await;
            }
        }
    }

    async fn on_property(self: &Arc<Self>, name: &str, data: Value, last_position: &mut Instant) {
        match name {
            "pause" => {
                let paused = data.as_bool().unwrap_or(false);
                self.paused.store(paused, Ordering::Relaxed);
                let snapshot = {
                    let mut state = self.state.write().await;
                    state.set_paused(paused);
                    state.clone()
                };
                log::debug!("mpv : pause = {paused} -> {:?}", snapshot.status);
                self.publish_state(&snapshot).await;
                self.write_session().await;
            }
            "time-pos" => {
                let Some(seconds) = data.as_f64() else {
                    return;
                };
                let position_ms = (seconds.max(0.0) * 1000.0).round() as u64;

                {
                    let mut state = self.state.write().await;
                    state.set_position(position_ms);
                }

                if last_position.elapsed() >= POSITION_INTERVAL {
                    *last_position = Instant::now();
                    let _ = self
                        .app
                        .emit("player://position", json!({ "positionMs": position_ms }));
                    // MPRIS n'expose pas de flux continu : on rafraîchit la
                    // position périodiquement (throttle dans `update_media`).
                    self.update_media().await;
                }
                self.persist_position().await;
            }
            "duration" => {
                let Some(seconds) = data.as_f64() else {
                    return;
                };
                let snapshot = {
                    let mut state = self.state.write().await;
                    state.set_duration((seconds.max(0.0) * 1000.0).round() as u64);
                    state.clone()
                };
                self.publish_state(&snapshot).await;
            }
            "volume" => {
                let Some(volume) = data.as_f64() else {
                    return;
                };
                let snapshot = {
                    let mut state = self.state.write().await;
                    state.set_volume(volume.round().clamp(0.0, 100.0) as u8);
                    state.clone()
                };
                self.publish_state(&snapshot).await;
                self.persist_position().await;
            }
            "playlist-pos" => {
                let Some(position) = data.as_i64() else {
                    return;
                };

                // `-1` = plus aucune entrée courante (fin de playlist). On garde
                // le morceau affiché pour pouvoir relancer la lecture.
                if position < 0 {
                    let snapshot = {
                        let mut state = self.state.write().await;
                        state.set_position(0);
                        state.clone()
                    };
                    self.publish_state(&snapshot).await;
                    return;
                }

                let position = position as usize;
                self.index.store(position, Ordering::Relaxed);

                let track_id = {
                    let queue = self.queue.read().await;
                    queue.get(position).map(|track| track.id.clone())
                };
                let snapshot = {
                    let mut state = self.state.write().await;
                    state.set_track(track_id);
                    state.clone()
                };
                self.publish_state(&snapshot).await;

                let (track, length, items) = {
                    let queue = self.queue.read().await;
                    (
                        queue.get(position).cloned(),
                        queue.len(),
                        queue.items().to_vec(),
                    )
                };
                let _ = self.app.emit(
                    "player://track",
                    json!({ "track": track, "index": position, "length": length }),
                );
                let _ = self.app.emit(
                    "player://queue",
                    json!({ "items": items, "index": position }),
                );
                self.persist_position().await;
            }
            "idle-active" if data.as_bool() == Some(true) => {
                if self.rebuilding.load(Ordering::Relaxed) {
                    return;
                }
                let snapshot = {
                    let mut state = self.state.write().await;
                    // mpv vient d'être lancé (playlist vide) ou un chargement est
                    // en cours : ce n'est pas une fin de lecture.
                    if matches!(state.status, Status::Idle | Status::Loading) {
                        return;
                    }
                    state.go_idle();
                    state.clone()
                };
                log::debug!("mpv : idle-active -> {:?}", snapshot.status);
                self.publish_state(&snapshot).await;
                self.write_session().await;
            }
            _ => {}
        }
    }

    async fn on_named_event(self: &Arc<Self>, name: &str, data: &Value) {
        match name {
            "start-file" => {
                let track = {
                    let index = self.index.load(Ordering::Relaxed);
                    let queue = self.queue.read().await;
                    queue.get(index).cloned()
                };
                if let Some(track) = &track {
                    let _ = self.history.send(track.id.clone());
                    self.cache_track(track.clone());
                }
                let track_id = track.as_ref().map(|track| track.id.clone());
                let snapshot = {
                    let mut state = self.state.write().await;
                    state.begin_load(track_id);
                    state.clone()
                };
                log::debug!("mpv : start-file -> {:?}", snapshot.status);
                self.publish_state(&snapshot).await;
            }
            "file-loaded" => {
                let snapshot = {
                    let mut state = self.state.write().await;
                    let paused = self.paused.load(Ordering::Relaxed);
                    state.file_loaded(paused);
                    state.clone()
                };
                log::debug!("mpv : file-loaded -> {:?}", snapshot.status);
                self.publish_state(&snapshot).await;
            }
            "end-file" => {
                let reason = data
                    .get("reason")
                    .and_then(Value::as_str)
                    .unwrap_or_default();

                if reason == "error" {
                    let detail = data
                        .get("file_error")
                        .and_then(Value::as_str)
                        .unwrap_or("fichier illisible")
                        .to_string();
                    log::warn!("mpv : {detail}");

                    let snapshot = {
                        let mut state = self.state.write().await;
                        state.fail(detail);
                        state.clone()
                    };
                    self.publish_state(&snapshot).await;

                    // Fichier corrompu : on saute au suivant après un court délai,
                    // sauf si l'utilisateur a relancé la lecture entre-temps.
                    let inner = Arc::clone(self);
                    tokio::spawn(async move {
                        tokio::time::sleep(Duration::from_secs(1)).await;
                        if inner.state.read().await.status != Status::Error {
                            return;
                        }
                        let client = {
                            inner
                                .engine
                                .lock()
                                .await
                                .as_ref()
                                .map(|engine| engine.client.clone())
                        };
                        if let Some(client) = client {
                            let _ = client.command("playlist-next", vec![json!("weak")]).await;
                        }
                    });
                }
            }
            _ => {}
        }
    }
}
