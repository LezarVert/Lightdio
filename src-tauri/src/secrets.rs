//! Stockage des mots de passe de serveurs dans le trousseau du système.
//!
//! Secret Service sous Linux, Credential Manager sous Windows, Keychain sous
//! macOS. La base ne garde qu'un mot de passe de secours quand le trousseau
//! n'est pas disponible.

use keyring::{Entry, Error as KeyringError};

use crate::error::AppError;

const SERVICE: &str = "com.lightdio.app";

#[derive(Debug, Clone, Copy, Default)]
pub struct SecretStore;

impl SecretStore {
    fn account(source_id: i64) -> String {
        format!("subsonic:{source_id}")
    }

    fn entry(source_id: i64) -> Result<Entry, AppError> {
        Entry::new(SERVICE, &Self::account(source_id))
            .map_err(|error| AppError::Invalid(format!("trousseau indisponible : {error}")))
    }

    pub fn store(&self, source_id: i64, password: &str) -> Result<(), AppError> {
        let entry = Self::entry(source_id)?;
        entry
            .set_password(password)
            .map_err(|error| AppError::Invalid(format!("écriture dans le trousseau : {error}")))
    }

    /// `Ok(None)` signifie simplement qu'aucun secret n'est enregistré.
    pub fn load(&self, source_id: i64) -> Result<Option<String>, AppError> {
        let entry = Self::entry(source_id)?;
        match entry.get_password() {
            Ok(password) => Ok(Some(password)),
            Err(KeyringError::NoEntry) => Ok(None),
            Err(error) => Err(AppError::Invalid(format!("lecture du trousseau : {error}"))),
        }
    }

    pub fn delete(&self, source_id: i64) -> Result<(), AppError> {
        let entry = Self::entry(source_id)?;
        match entry.delete_credential() {
            Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
            Err(error) => Err(AppError::Invalid(format!(
                "suppression dans le trousseau : {error}"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_compte_depend_de_la_source() {
        assert_eq!(SecretStore::account(7), "subsonic:7");
        assert_ne!(SecretStore::account(7), SecretStore::account(8));
    }

    #[test]
    #[ignore = "nécessite un trousseau de session (Secret Service / Credential Manager)"]
    fn stocke_et_relit_un_secret() {
        let store = SecretStore;
        store.store(999_999, "secret-de-test").unwrap();
        assert_eq!(
            store.load(999_999).unwrap().as_deref(),
            Some("secret-de-test")
        );
        store.delete(999_999).unwrap();
        assert!(store.load(999_999).unwrap().is_none());
    }
}
