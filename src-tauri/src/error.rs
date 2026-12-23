use serde::{Serialize, Serializer};

/// Erreurs remontées à l'interface.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("moteur audio introuvable : {0}")]
    EngineMissing(String),

    #[error("moteur audio indisponible : {0}")]
    EngineUnavailable(String),

    #[error("erreur mpv : {0}")]
    Mpv(String),

    #[error("source de musique : {0}")]
    Provider(String),

    #[error("{0}")]
    Invalid(String),

    #[error("erreur de base de données : {0}")]
    Db(#[from] rusqlite::Error),

    #[error("erreur d'entrée/sortie : {0}")]
    Io(#[from] std::io::Error),
}

// Tauri exige que l'erreur soit sérialisable pour la renvoyer au frontend.
impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}
