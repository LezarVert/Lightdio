//! Cache de streaming : conserve localement les morceaux distants écoutés.
//!
//! Le nom de fichier est dérivé de la source et de l'identifiant distant : il
//! ne dépend ni du titre ni du serveur, et permet donc de retrouver un morceau
//! déjà téléchargé même quand l'album est rouvert plus tard.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use uuid::Uuid;

use crate::error::AppError;

/// Un morceau peut être volumineux (DSD, FLAC 24 bits) : on laisse le temps
/// au téléchargement sans bloquer indéfiniment en cas de réseau perdu.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);

/// Résultat d'une demande de mise en cache.
pub enum Stored {
    /// Le fichier est présent (téléchargé maintenant ou auparavant) avec sa taille.
    Ready(u64),
    /// Un téléchargement identique est déjà en cours.
    Busy,
}

#[derive(Clone)]
pub struct StreamCache {
    directory: Arc<PathBuf>,
    http: reqwest::Client,
    in_flight: Arc<Mutex<HashSet<String>>>,
}

impl StreamCache {
    pub fn new(directory: PathBuf) -> Result<Self, AppError> {
        std::fs::create_dir_all(&directory)?;

        let http = reqwest::Client::builder()
            .timeout(DOWNLOAD_TIMEOUT)
            .build()
            .map_err(|error| AppError::Provider(format!("client de cache : {error}")))?;

        Ok(Self {
            directory: Arc::new(directory),
            http,
            in_flight: Arc::new(Mutex::new(HashSet::new())),
        })
    }

    pub fn path(&self, source_id: i64, track_id: &str) -> PathBuf {
        path(&self.directory, source_id, track_id)
    }

    pub fn is_cached(&self, source_id: i64, track_id: &str) -> bool {
        file_size(&self.path(source_id, track_id)).is_some()
    }

    /// Chemin local utilisable par mpv, si le morceau est déjà en cache.
    pub fn local_uri(&self, source_id: i64, track_id: &str) -> Option<String> {
        let path = self.path(source_id, track_id);
        file_size(&path)?;
        Some(path.to_string_lossy().into_owned())
    }

    /// Télécharge le morceau si nécessaire. L'écriture est atomique : un
    /// fichier `.part` n'est renommé qu'une fois complet.
    pub async fn store(
        &self,
        source_id: i64,
        track_id: &str,
        url: &str,
    ) -> Result<Stored, AppError> {
        let destination = self.path(source_id, track_id);
        if let Some(size) = file_size(&destination) {
            return Ok(Stored::Ready(size));
        }

        let key = format!("{source_id}:{track_id}");
        {
            let mut jobs = self
                .in_flight
                .lock()
                .map_err(|_| AppError::Invalid("cache de streaming verrouillé".to_string()))?;
            if !jobs.insert(key.clone()) {
                return Ok(Stored::Busy);
            }
        }

        let result = self.download(url, &destination).await;

        if let Ok(mut jobs) = self.in_flight.lock() {
            jobs.remove(&key);
        }

        result.map(Stored::Ready)
    }

    async fn download(&self, url: &str, destination: &Path) -> Result<u64, AppError> {
        let response = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|error| AppError::Provider(format!("cache hors-ligne : {error}")))?;

        if !response.status().is_success() {
            return Err(AppError::Provider(format!(
                "cache hors-ligne : HTTP {}",
                response.status()
            )));
        }

        let bytes = response
            .bytes()
            .await
            .map_err(|error| AppError::Provider(format!("cache hors-ligne : {error}")))?;

        if bytes.is_empty() {
            return Err(AppError::Provider(
                "cache hors-ligne : réponse vide".to_string(),
            ));
        }

        let size = bytes.len() as u64;
        let destination = destination.to_path_buf();
        let temporary = destination.with_extension("part");

        tokio::task::spawn_blocking(move || -> Result<(), std::io::Error> {
            std::fs::write(&temporary, &bytes)?;
            std::fs::rename(&temporary, &destination)
        })
        .await
        .map_err(|error| AppError::Invalid(format!("tâche de cache interrompue : {error}")))??;

        Ok(size)
    }

    /// Vide tout le cache. Les métadonnées associées sont gérées par la base.
    pub fn clear(&self) -> Result<(), AppError> {
        match std::fs::remove_dir_all(self.directory.as_ref()) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        std::fs::create_dir_all(self.directory.as_ref())?;
        Ok(())
    }

    /// Supprime uniquement les fichiers d'une source (serveur retiré).
    pub fn clear_source(&self, source_id: i64) -> Result<(), AppError> {
        let prefix = format!("{source_id}-");
        let entries = match std::fs::read_dir(self.directory.as_ref()) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error.into()),
        };

        for entry in entries {
            let entry = entry?;
            if entry.file_name().to_string_lossy().starts_with(&prefix) {
                std::fs::remove_file(entry.path())?;
            }
        }
        Ok(())
    }
}

fn path(directory: &Path, source_id: i64, track_id: &str) -> PathBuf {
    let key = format!("{source_id}:{track_id}");
    let hash = Uuid::new_v5(&Uuid::NAMESPACE_OID, key.as_bytes());
    directory.join(format!("{source_id}-{hash}.audio"))
}

fn file_size(path: &Path) -> Option<u64> {
    let metadata = path.metadata().ok()?;
    (metadata.is_file() && metadata.len() > 0).then_some(metadata.len())
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    fn temporary_directory() -> PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "lightdio-streams-{}-{}",
            std::process::id(),
            Uuid::new_v4()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        directory
    }

    #[test]
    fn le_chemin_est_stable_et_depend_de_la_source() {
        let directory = temporary_directory();
        let cache = StreamCache::new(directory.clone()).unwrap();

        let first = cache.path(1, "so1");
        assert_eq!(first, cache.path(1, "so1"));
        assert_ne!(first, cache.path(2, "so1"));
        assert_ne!(first, cache.path(1, "so2"));

        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn detection_et_suppression_ciblee_par_source() {
        let directory = temporary_directory();
        let cache = StreamCache::new(directory.clone()).unwrap();

        let one = cache.path(1, "so1");
        let ten = cache.path(10, "so1");
        std::fs::write(&one, b"audio").unwrap();
        std::fs::write(&ten, b"audio").unwrap();
        assert!(cache.is_cached(1, "so1"));

        cache.clear_source(1).unwrap();
        assert!(!one.exists());
        assert!(ten.exists(), "la source 10 ne doit pas être touchée");

        cache.clear().unwrap();
        assert!(!cache.is_cached(10, "so1"));

        let _ = std::fs::remove_dir_all(directory);
    }

    #[tokio::test]
    async fn telecharge_et_reutilise_le_fichier() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let payload = b"fLaC-audio".to_vec();
        let body = payload.clone();

        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0u8; 1024];
            let _ = socket.read(&mut request).await.unwrap();
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            socket.write_all(header.as_bytes()).await.unwrap();
            socket.write_all(&body).await.unwrap();
        });

        let directory = temporary_directory();
        let cache = StreamCache::new(directory.clone()).unwrap();
        let url = format!("http://{address}/stream");
        let stored = cache.store(3, "so9", &url).await.unwrap();
        assert!(matches!(stored, Stored::Ready(10)));
        assert!(cache.is_cached(3, "so9"));
        assert_eq!(
            cache.local_uri(3, "so9"),
            Some(cache.path(3, "so9").to_string_lossy().into_owned())
        );
        assert_eq!(std::fs::read(cache.path(3, "so9")).unwrap(), payload);

        server.await.unwrap();

        // Deuxième appel : aucun serveur nécessaire, le fichier est réutilisé.
        let again = cache.store(3, "so9", &url).await.unwrap();
        assert!(matches!(again, Stored::Ready(10)));

        let _ = std::fs::remove_dir_all(directory);
    }
}
