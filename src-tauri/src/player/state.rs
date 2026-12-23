//! Machine à états du lecteur.
//!
//! Un seul état à la fois, transitions explicites : pas de `isPlaying && !isLoading`
//! éparpillé dans l'UI.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Idle,
    Loading,
    Playing,
    Paused,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    #[default]
    Off,
    One,
    All,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerState {
    pub status: Status,
    pub track_id: Option<String>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: u8,
    pub repeat: Repeat,
    pub shuffle: bool,
    pub error: Option<String>,
}

impl PlayerState {
    pub fn new(volume: u8) -> Self {
        Self {
            status: Status::Idle,
            track_id: None,
            position_ms: 0,
            duration_ms: 0,
            volume: volume.min(100),
            repeat: Repeat::Off,
            shuffle: false,
            error: None,
        }
    }

    /// État restauré depuis la session précédente, sans moteur audio démarré.
    pub fn restore(&mut self, position_ms: u64, duration_ms: u64) {
        self.status = Status::Paused;
        self.position_ms = position_ms;
        self.duration_ms = duration_ms;
    }

    /// Un nouveau fichier commence à charger.
    pub fn begin_load(&mut self, track_id: Option<String>) {
        self.status = Status::Loading;
        self.track_id = track_id;
        self.position_ms = 0;
        self.duration_ms = 0;
        self.error = None;
    }

    /// mpv a fini de charger le fichier.
    pub fn file_loaded(&mut self, paused: bool) {
        if self.status == Status::Idle {
            return;
        }
        self.status = if paused {
            Status::Paused
        } else {
            Status::Playing
        };
        self.error = None;
    }

    pub fn set_paused(&mut self, paused: bool) {
        if paused {
            if matches!(self.status, Status::Playing | Status::Loading) {
                self.status = Status::Paused;
            }
        } else if self.status == Status::Paused {
            self.status = Status::Playing;
        }
    }

    /// Plus rien à jouer (fin de playlist ou `stop`). Le morceau courant reste
    /// affiché : l'utilisateur peut relancer la lecture d'un clic.
    pub fn go_idle(&mut self) {
        self.status = Status::Idle;
        self.position_ms = 0;
    }

    pub fn fail(&mut self, message: impl Into<String>) {
        self.status = Status::Error;
        self.error = Some(message.into());
    }

    pub fn set_position(&mut self, position_ms: u64) {
        if matches!(
            self.status,
            Status::Playing | Status::Paused | Status::Loading
        ) {
            self.position_ms = position_ms;
        }
    }

    pub fn set_duration(&mut self, duration_ms: u64) {
        self.duration_ms = duration_ms;
    }

    pub fn set_track(&mut self, track_id: Option<String>) {
        self.track_id = track_id;
    }

    pub fn set_volume(&mut self, volume: u8) {
        self.volume = volume.min(100);
    }

    pub fn set_repeat(&mut self, repeat: Repeat) {
        self.repeat = repeat;
    }

    pub fn set_shuffle(&mut self, shuffle: bool) {
        self.shuffle = shuffle;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> PlayerState {
        PlayerState::new(70)
    }

    #[test]
    fn cycle_nominal() {
        let mut state = state();
        assert_eq!(state.status, Status::Idle);

        state.begin_load(Some("a".into()));
        assert_eq!(state.status, Status::Loading);
        assert_eq!(state.track_id.as_deref(), Some("a"));

        state.file_loaded(false);
        assert_eq!(state.status, Status::Playing);

        state.set_paused(true);
        assert_eq!(state.status, Status::Paused);

        state.set_paused(false);
        assert_eq!(state.status, Status::Playing);

        state.go_idle();
        assert_eq!(state.status, Status::Idle);
        // Le morceau reste affiché : la lecture peut repartir d'un clic.
        assert_eq!(state.track_id.as_deref(), Some("a"));
        assert_eq!(state.position_ms, 0);
    }

    #[test]
    fn un_arret_garde_le_morceau_courant() {
        let mut state = state();
        state.begin_load(Some("a".into()));
        state.file_loaded(false);
        state.set_duration(180_000);
        state.set_position(42_000);

        state.go_idle();

        assert_eq!(state.status, Status::Idle);
        assert_eq!(state.track_id.as_deref(), Some("a"));
        assert_eq!(state.duration_ms, 180_000);
        assert_eq!(state.position_ms, 0);
    }

    #[test]
    fn pause_ignoree_hors_lecture() {
        let mut state = state();
        state.set_paused(true);
        assert_eq!(state.status, Status::Idle);

        state.begin_load(None);
        state.fail("fichier corrompu");
        assert_eq!(state.status, Status::Error);

        state.set_paused(true);
        assert_eq!(state.status, Status::Error);
    }

    #[test]
    fn la_position_ne_bouge_pas_a_l_arret() {
        let mut state = state();
        state.set_position(5_000);
        assert_eq!(state.position_ms, 0);

        state.begin_load(None);
        state.file_loaded(false);
        state.set_position(5_000);
        assert_eq!(state.position_ms, 5_000);

        state.go_idle();
        state.set_position(9_000);
        assert_eq!(state.position_ms, 0);
    }

    #[test]
    fn volume_borne() {
        let mut state = state();
        state.set_volume(140);
        assert_eq!(state.volume, 100);

        let state = PlayerState::new(250);
        assert_eq!(state.volume, 100);
    }

    #[test]
    fn une_erreur_est_effacee_au_chargement_suivant() {
        let mut state = state();
        state.begin_load(Some("a".into()));
        state.fail("boom");
        assert_eq!(state.error.as_deref(), Some("boom"));

        state.begin_load(Some("b".into()));
        assert_eq!(state.error, None);
        assert_eq!(state.track_id.as_deref(), Some("b"));
    }
}
