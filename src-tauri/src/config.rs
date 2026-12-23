//! Chemins de l'application (données, base, caches) et réglages persistés.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::error::AppError;

pub struct Paths {
    pub database: PathBuf,
    pub artwork: PathBuf,
    pub streams: PathBuf,
    pub session: PathBuf,
    pub settings: PathBuf,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub mpv_path: Option<String>,
}

impl Settings {
    pub fn read(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn write(&self, path: &Path) -> Result<(), AppError> {
        let raw = serde_json::to_string_pretty(self)
            .map_err(|error| AppError::Invalid(format!("réglages illisibles : {error}")))?;
        let temporary = path.with_extension("json.tmp");
        std::fs::write(&temporary, raw)?;
        std::fs::rename(temporary, path)?;
        Ok(())
    }
}

impl Paths {
    pub fn resolve(app: &AppHandle) -> Result<Self, AppError> {
        let data = app
            .path()
            .app_data_dir()
            .map_err(|error| AppError::Invalid(format!("dossier de données : {error}")))?;

        std::fs::create_dir_all(&data)?;
        let artwork = data.join("artwork");
        std::fs::create_dir_all(&artwork)?;
        let streams = data.join("streams");
        std::fs::create_dir_all(&streams)?;

        Ok(Self {
            database: data.join("lightdio.sqlite3"),
            artwork,
            streams,
            session: data.join("session.json"),
            settings: data.join("settings.json"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relit_le_chemin_mpv_persiste() {
        let directory = std::env::temp_dir().join(format!(
            "lightdio-settings-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("settings.json");

        Settings {
            mpv_path: Some("/opt/mpv/bin/mpv".to_string()),
        }
        .write(&path)
        .unwrap();

        let read = Settings::read(&path);
        assert_eq!(read.mpv_path.as_deref(), Some("/opt/mpv/bin/mpv"));

        let _ = std::fs::remove_dir_all(directory);
    }
}
