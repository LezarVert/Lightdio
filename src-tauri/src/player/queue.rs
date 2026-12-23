//! File d'attente côté application.
//!
//! La playlist réelle vit dans mpv (c'est lui qui gère le gapless) ; cette structure
//! n'est que le miroir nécessaire pour savoir quel morceau correspond à quel index.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    /// Identifiant stable côté application.
    pub id: String,
    /// Ce que mpv sait ouvrir : chemin absolu ou URL HTTP.
    pub uri: String,
    pub title: String,
    pub artist: Option<String>,
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub album: Option<String>,
    #[serde(default)]
    pub album_id: Option<String>,
    #[serde(default)]
    pub artist_id: Option<String>,
    #[serde(default)]
    pub cover_key: Option<String>,
    /// Source distante d'origine (`None` pour un fichier local).
    #[serde(default)]
    pub source_id: Option<i64>,
    /// Identifiant du morceau chez le serveur, pour le cache hors-ligne.
    #[serde(default)]
    pub remote_id: Option<String>,
}

#[derive(Debug, Default)]
pub struct Queue {
    items: Vec<Track>,
    /// Ordre d'origine, conservé uniquement quand le shuffle est actif.
    original: Option<Vec<Track>>,
}

impl Queue {
    pub fn replace(&mut self, items: Vec<Track>) {
        self.items = items;
        self.original = None;
    }

    /// Restaure une file persistée (session précédente).
    pub fn restore(&mut self, items: Vec<Track>, original: Option<Vec<Track>>) {
        self.items = items;
        self.original = original;
    }

    /// Ajoute en fin de file et retourne l'index du premier morceau ajouté.
    pub fn append(&mut self, items: Vec<Track>) -> usize {
        if let Some(original) = &mut self.original {
            original.extend(items.iter().cloned());
        }
        let start = self.items.len();
        self.items.extend(items);
        start
    }

    /// Insère `items` à `index` (borné à la fin de la file).
    pub fn insert(&mut self, index: usize, items: Vec<Track>) -> usize {
        if let Some(original) = &mut self.original {
            original.extend(items.iter().cloned());
        }
        let index = index.min(self.items.len());
        self.items.splice(index..index, items);
        index
    }

    /// Active ou coupe le shuffle. Retourne le nouvel index courant.
    ///
    /// Le morceau en cours passe en tête et le reste est mélangé : un tour de
    /// shuffle est donc une permutation, sans répétition avant épuisement.
    pub fn set_shuffle(&mut self, on: bool, current: usize) -> usize {
        if on {
            if self.original.is_none() {
                self.original = Some(self.items.clone());
            }
            if self.items.len() <= 1 {
                return current;
            }

            let current_track = self.items.get(current).cloned();
            let mut rest: Vec<Track> = self
                .items
                .iter()
                .enumerate()
                .filter(|(index, _)| *index != current)
                .map(|(_, track)| track.clone())
                .collect();

            shuffle_with_seed(&mut rest, seed());
            if let Some(track) = current_track {
                rest.insert(0, track);
            }
            self.items = rest;
            0
        } else if let Some(original) = self.original.take() {
            let current_track = self.items.get(current).cloned();
            self.items = original;
            current_track
                .and_then(|track| self.index_of(&track))
                .unwrap_or_else(|| current.min(self.items.len().saturating_sub(1)))
        } else {
            current
        }
    }

    /// Retire un morceau. Retourne le nouvel index si la file n'est pas vide.
    pub fn remove(&mut self, index: usize) -> Option<usize> {
        if index >= self.items.len() {
            return None;
        }
        let removed = self.items.remove(index);
        if let Some(original) = &mut self.original
            && let Some(position) = original
                .iter()
                .position(|track| same_track(track, &removed))
        {
            original.remove(position);
        }
        if self.items.is_empty() {
            self.original = None;
            None
        } else {
            Some(index.min(self.items.len() - 1))
        }
    }

    /// Déplace un morceau dans la file.
    pub fn move_item(&mut self, from: usize, to: usize) -> Option<usize> {
        if from >= self.items.len() || to >= self.items.len() || from == to {
            return None;
        }
        let track = self.items.remove(from);
        self.items.insert(to, track);
        Some(to)
    }

    pub fn index_of(&self, track: &Track) -> Option<usize> {
        self.items.iter().position(|item| same_track(item, track))
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&Track> {
        self.items.get(index)
    }

    pub fn items(&self) -> &[Track] {
        &self.items
    }

    /// Ordre d'avant le shuffle, conservé pour pouvoir le désactiver.
    pub fn original(&self) -> Option<&Vec<Track>> {
        self.original.as_ref()
    }

    /// Ramène un index quelconque dans les bornes de la file.
    pub fn clamp_index(&self, index: usize) -> usize {
        if self.items.is_empty() {
            0
        } else {
            index.min(self.items.len() - 1)
        }
    }
}

fn same_track(a: &Track, b: &Track) -> bool {
    a.id == b.id && a.uri == b.uri
}

fn seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9_7f4a_7c15)
}

/// Fisher-Yates avec un xorshift déterministe quand une graine est fournie.
fn shuffle_with_seed(items: &mut [Track], mut state: u64) {
    if state == 0 {
        state = 0x9e37_79b9_7f4a_7c15;
    }
    for index in (1..items.len()).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let swap = (state as usize) % (index + 1);
        items.swap(index, swap);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str) -> Track {
        Track {
            id: id.to_string(),
            uri: format!("/musique/{id}.flac"),
            title: id.to_string(),
            artist: None,
            duration_ms: None,
            album: None,
            album_id: None,
            artist_id: None,
            cover_key: None,
            source_id: None,
            remote_id: None,
        }
    }

    #[test]
    fn index_hors_bornes_ramene_dans_la_file() {
        let mut queue = Queue::default();
        assert_eq!(queue.clamp_index(7), 0);

        queue.replace(vec![track("a"), track("b"), track("c")]);
        assert_eq!(queue.clamp_index(0), 0);
        assert_eq!(queue.clamp_index(2), 2);
        assert_eq!(queue.clamp_index(99), 2);
    }

    #[test]
    fn ajout_et_insertion_preservent_l_ordre() {
        let mut queue = Queue::default();
        assert_eq!(queue.append(vec![track("a"), track("b")]), 0);
        assert_eq!(queue.len(), 2);

        assert_eq!(queue.insert(1, vec![track("x"), track("y")]), 1);
        let ids: Vec<&str> = queue
            .items()
            .iter()
            .map(|track| track.id.as_str())
            .collect();
        assert_eq!(ids, ["a", "x", "y", "b"]);

        assert_eq!(queue.insert(99, vec![track("z")]), 4);
        assert_eq!(queue.get(4).map(|track| track.id.as_str()), Some("z"));
    }

    #[test]
    fn remplacement_et_vidage() {
        let mut queue = Queue::default();
        queue.replace(vec![track("a")]);
        assert_eq!(queue.len(), 1);
        assert_eq!(queue.get(0).map(|t| t.id.as_str()), Some("a"));

        queue.replace(vec![track("x"), track("y")]);
        assert_eq!(queue.len(), 2);
        assert_eq!(queue.get(1).map(|t| t.id.as_str()), Some("y"));

        queue.replace(Vec::new());
        assert_eq!(queue.len(), 0);
        assert!(queue.get(0).is_none());
    }

    #[test]
    fn shuffle_est_une_permutation_sans_repetition() {
        let mut queue = Queue::default();
        let original: Vec<Track> = (0..500).map(|i| track(&format!("t{i}"))).collect();
        queue.replace(original.clone());

        let index = queue.set_shuffle(true, 42);
        assert_eq!(index, 0);
        assert_eq!(queue.get(0).map(|t| t.id.as_str()), Some("t42"));
        assert_eq!(queue.len(), 500);

        let mut ids: Vec<&str> = queue.items().iter().map(|t| t.id.as_str()).collect();
        ids.sort_unstable();
        let mut expected: Vec<&str> = original.iter().map(|t| t.id.as_str()).collect();
        expected.sort_unstable();
        assert_eq!(ids, expected, "le shuffle doit être une permutation exacte");

        // Retour à l'ordre d'origine, morceau courant conservé.
        let restored = queue.set_shuffle(false, 0);
        assert_eq!(queue.get(restored).map(|t| t.id.as_str()), Some("t42"));
        assert_eq!(queue.get(0).map(|t| t.id.as_str()), Some("t0"));
    }

    #[test]
    fn retrait_et_deplacement() {
        let mut queue = Queue::default();
        queue.replace(vec![track("a"), track("b"), track("c")]);

        assert_eq!(queue.move_item(0, 2), Some(2));
        let ids: Vec<&str> = queue
            .items()
            .iter()
            .map(|track| track.id.as_str())
            .collect();
        assert_eq!(ids, ["b", "c", "a"]);

        assert_eq!(queue.remove(1), Some(1));
        assert_eq!(queue.len(), 2);
        assert_eq!(queue.get(1).map(|t| t.id.as_str()), Some("a"));
        assert_eq!(queue.remove(0), Some(0));
        assert_eq!(queue.remove(0), None);
        assert_eq!(queue.len(), 0);
    }
}
