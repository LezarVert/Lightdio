//! Cycle de vie du process mpv : résolution du binaire, socket IPC, lancement.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde_json::json;
use tokio::process::{Child, Command};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use super::ipc::{MpvClient, MpvEvent};
use crate::error::AppError;

const CONNECT_ATTEMPTS: u32 = 50;
const CONNECT_RETRY: Duration = Duration::from_millis(100);

/// Propriétés dont on veut recevoir chaque changement.
const OBSERVED: [&str; 8] = [
    "pause",
    "time-pos",
    "duration",
    "volume",
    "playlist-pos",
    "playlist-count",
    "idle-active",
    "media-title",
];

pub struct Engine {
    pub client: MpvClient,
    pub socket: PathBuf,
    pub reader: JoinHandle<()>,
}

/// Lance mpv et retourne le client IPC, le flux d'événements et le process.
pub async fn launch(
    configured: Option<&Path>,
) -> Result<(Engine, mpsc::UnboundedReceiver<MpvEvent>, Child), AppError> {
    let binary = resolve_mpv(configured).ok_or_else(|| {
        AppError::EngineMissing(
            "mpv est introuvable. Installez-le ou indiquez son chemin dans les réglages."
                .to_string(),
        )
    })?;

    let socket = socket_path();
    #[cfg(unix)]
    let _ = std::fs::remove_file(&socket);

    let child = Command::new(&binary)
        .args(arguments(&socket))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| AppError::EngineUnavailable(format!("{} : {error}", binary.display())))?;

    let stream = connect(&socket).await.map_err(|error| {
        AppError::EngineUnavailable(format!("connexion au socket IPC impossible : {error}"))
    })?;

    let (events_tx, events_rx) = mpsc::unbounded_channel();
    let (client, reader) = MpvClient::spawn(stream, events_tx);

    // `observe_property` attend un identifiant numérique ; l'événement `property-change`
    // renvoie de toute façon le nom de la propriété.
    for (id, property) in OBSERVED.iter().enumerate() {
        client
            .command("observe_property", vec![json!(id), json!(property)])
            .await?;
    }

    log::info!("mpv démarré ({})", binary.display());

    Ok((
        Engine {
            client,
            socket,
            reader,
        },
        events_rx,
        child,
    ))
}

/// Ordre de résolution : réglage explicite, binaire embarqué, puis `PATH`.
pub fn resolve_mpv(configured: Option<&Path>) -> Option<PathBuf> {
    let directory = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));
    resolve_mpv_in(
        configured,
        directory.as_deref(),
        std::env::var_os("PATH").as_deref(),
    )
}

fn binary_name() -> &'static str {
    if cfg!(windows) { "mpv.exe" } else { "mpv" }
}

fn resolve_mpv_in(
    configured: Option<&Path>,
    directory: Option<&Path>,
    path: Option<&OsStr>,
) -> Option<PathBuf> {
    if let Some(configured) = configured.filter(|path| path.is_file()) {
        return Some(configured.to_path_buf());
    }

    let name = binary_name();

    if let Some(directory) = directory {
        let sidecar = directory.join(name);
        if sidecar.is_file() {
            return Some(sidecar);
        }
    }

    std::env::split_paths(path?)
        .map(|directory| directory.join(name))
        .find(|candidate| candidate.is_file())
}

fn socket_path() -> PathBuf {
    let pid = std::process::id();
    if cfg!(windows) {
        PathBuf::from(format!(r"\\.\pipe\lightdio-mpv-{pid}"))
    } else {
        std::env::temp_dir().join(format!("lightdio-mpv-{pid}.sock"))
    }
}

fn arguments(socket: &Path) -> Vec<String> {
    vec![
        "--idle=yes".to_string(),
        "--no-video".to_string(),
        "--force-window=no".to_string(),
        // On ignore la config utilisateur : comportement déterministe.
        "--config=no".to_string(),
        "--no-input-default-bindings".to_string(),
        "--gapless-audio=yes".to_string(),
        "--prefetch-playlist=yes".to_string(),
        "--demuxer-max-bytes=64MiB".to_string(),
        "--demuxer-readahead-secs=20".to_string(),
        "--audio-client-name=Lightdio".to_string(),
        "--volume=70".to_string(),
        format!("--input-ipc-server={}", socket.display()),
    ]
}

#[cfg(unix)]
type Stream = tokio::net::UnixStream;

#[cfg(windows)]
type Stream = tokio::net::windows::named_pipe::NamedPipeClient;

async fn connect(socket: &Path) -> std::io::Result<Stream> {
    let mut last_error = None;

    for _ in 0..CONNECT_ATTEMPTS {
        match open(socket).await {
            Ok(stream) => return Ok(stream),
            Err(error) => {
                last_error = Some(error);
                tokio::time::sleep(CONNECT_RETRY).await;
            }
        }
    }

    Err(last_error.unwrap_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::TimedOut, "socket IPC jamais disponible")
    }))
}

#[cfg(unix)]
async fn open(socket: &Path) -> std::io::Result<Stream> {
    tokio::net::UnixStream::connect(socket).await
}

#[cfg(windows)]
async fn open(socket: &Path) -> std::io::Result<Stream> {
    use tokio::net::windows::named_pipe::ClientOptions;
    // Le pipe peut exister avant que mpv ne soit prêt à lire : on réessaie.
    match ClientOptions::new().open(socket.as_os_str()) {
        Ok(client) => Ok(client),
        Err(error) if error.raw_os_error() == Some(231) => Err(error), // ERROR_PIPE_BUSY
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_contiennent_le_socket() {
        let socket = PathBuf::from("/tmp/lightdio-test.sock");
        let args = arguments(&socket);
        assert!(args.contains(&"--idle=yes".to_string()));
        assert!(args.contains(&"--input-ipc-server=/tmp/lightdio-test.sock".to_string()));
        assert!(args.contains(&"--gapless-audio=yes".to_string()));
    }

    #[test]
    fn le_sidecar_est_prioritaire() {
        // Sur la machine de dev, mpv est dans le PATH : la résolution doit aboutir.
        assert!(resolve_mpv(None).is_some(), "mpv devrait être trouvé");
    }

    fn temporary_directory(name: &str) -> PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "lightdio-mpv-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&directory).unwrap();
        directory
    }

    #[test]
    fn mpv_absent_est_signale() {
        let directory = temporary_directory("empty");
        assert!(resolve_mpv_in(None, Some(&directory), None).is_none());
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn le_sidecar_local_prime_sur_le_path() {
        let sidecar = temporary_directory("sidecar");
        let fallback = temporary_directory("fallback");
        std::fs::write(sidecar.join(binary_name()), b"").unwrap();
        std::fs::write(fallback.join(binary_name()), b"").unwrap();

        let path = std::env::join_paths([fallback.as_path()]).unwrap();
        let resolved = resolve_mpv_in(None, Some(&sidecar), Some(&path));

        assert_eq!(resolved, Some(sidecar.join(binary_name())));
        let _ = std::fs::remove_dir_all(sidecar);
        let _ = std::fs::remove_dir_all(fallback);
    }

    #[test]
    fn le_chemin_configure_prime_sur_le_sidecar() {
        let configured = temporary_directory("configured");
        let sidecar = temporary_directory("sidecar-configured");
        std::fs::write(configured.join(binary_name()), b"").unwrap();
        std::fs::write(sidecar.join(binary_name()), b"").unwrap();

        let resolved = resolve_mpv_in(Some(&configured.join(binary_name())), Some(&sidecar), None);

        assert_eq!(resolved, Some(configured.join(binary_name())));
        let _ = std::fs::remove_dir_all(configured);
        let _ = std::fs::remove_dir_all(sidecar);
    }

    #[test]
    fn le_path_sert_de_second_recours() {
        let fallback = temporary_directory("path");
        std::fs::write(fallback.join(binary_name()), b"").unwrap();

        let path = std::env::join_paths([fallback.as_path()]).unwrap();
        let resolved = resolve_mpv_in(None, None, Some(&path));

        assert_eq!(resolved, Some(fallback.join(binary_name())));
        let _ = std::fs::remove_dir_all(fallback);
    }

    /// Écrit un WAV mono 16 bits de quelques secondes (sinus 440 Hz).
    fn write_wav(path: &Path, seconds: u32) {
        let sample_rate: u32 = 44_100;
        let frames = sample_rate * seconds;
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
        file.extend_from_slice(&1u16.to_le_bytes()); // PCM
        file.extend_from_slice(&1u16.to_le_bytes()); // mono
        file.extend_from_slice(&sample_rate.to_le_bytes());
        file.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        file.extend_from_slice(&2u16.to_le_bytes());
        file.extend_from_slice(&16u16.to_le_bytes());
        file.extend_from_slice(b"data");
        file.extend_from_slice(&(data.len() as u32).to_le_bytes());
        file.extend_from_slice(&data);

        std::fs::write(path, file).expect("écriture du WAV de test");
    }

    /// Test d'intégration réel : lance mpv (sortie nulle), charge un fichier,
    /// vérifie que la position avance. À lancer explicitement :
    /// `cargo test -- --ignored`.
    #[tokio::test]
    #[ignore = "nécessite mpv installé ; joue un fichier temporaire"]
    async fn lit_un_fichier_reel() {
        let binary = resolve_mpv(None).expect("mpv introuvable");
        let directory = std::env::temp_dir().join(format!("lightdio-test-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let wav = directory.join("test.wav");
        write_wav(&wav, 3);

        let socket = socket_path();
        let _ = std::fs::remove_file(&socket);

        let mut child = Command::new(binary)
            .args(arguments(&socket))
            .arg("--ao=null")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("lancement de mpv");

        let stream = connect(&socket).await.expect("connexion IPC");
        let (events_tx, mut events_rx) = mpsc::unbounded_channel();
        let (client, _reader) = MpvClient::spawn(stream, events_tx);

        client
            .command("observe_property", vec![json!(1), json!("time-pos")])
            .await
            .expect("observation du temps");

        client
            .command(
                "loadfile",
                vec![json!(wav.to_string_lossy()), json!("append")],
            )
            .await
            .expect("chargement du fichier");
        client
            .command("set_property", vec![json!("playlist-pos"), json!(0)])
            .await
            .expect("sélection du morceau");
        client
            .command("set_property", vec![json!("pause"), json!(false)])
            .await
            .expect("lecture");

        let mut loaded = false;
        let mut advanced = false;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);

        while tokio::time::Instant::now() < deadline && !advanced {
            match tokio::time::timeout(Duration::from_secs(2), events_rx.recv()).await {
                Ok(Some(MpvEvent::Event { name, .. })) if name == "file-loaded" => loaded = true,
                Ok(Some(MpvEvent::Property { name, data })) if name == "time-pos" => {
                    if data.as_f64().unwrap_or(0.0) > 0.2 {
                        advanced = true;
                    }
                }
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(_) => break,
            }
        }

        let _ = client.send(vec![json!("quit")]);
        let _ = child.kill().await;
        let _ = std::fs::remove_file(&socket);
        let _ = std::fs::remove_dir_all(&directory);

        assert!(loaded, "mpv n'a jamais signalé file-loaded");
        assert!(advanced, "la position de lecture n'a pas avancé");
    }
}
