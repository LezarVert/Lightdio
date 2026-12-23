//! Client Subsonic / Navidrome (authentification salée, réponses JSON).
//!
//! Toutes les requêtes portent les paramètres d'authentification :
//! `u=<user>&t=md5(password+salt)&s=<salt>&v=1.16.1&c=Lightdio&f=json`.

use std::time::Duration;

use md5::{Digest, Md5};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::AppError;

const API_VERSION: &str = "1.16.1";
const CLIENT_NAME: &str = "Lightdio";
const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, thiserror::Error)]
pub enum SubsonicError {
    #[error("identifiants refusés par le serveur")]
    Unauthorized,
    #[error("serveur Subsonic : {0}")]
    Api(String),
    #[error("serveur injoignable : {0}")]
    Network(String),
    #[error("réponse Subsonic invalide : {0}")]
    Decode(String),
}

impl From<SubsonicError> for AppError {
    fn from(error: SubsonicError) -> Self {
        AppError::Provider(error.to_string())
    }
}

#[derive(Deserialize)]
struct Envelope {
    #[serde(rename = "subsonic-response")]
    response: Response,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Response {
    status: String,
    #[serde(default)]
    error: Option<ApiError>,
    #[serde(default)]
    artists: Option<ArtistsPayload>,
    #[serde(default)]
    artist: Option<ArtistPayload>,
    #[serde(default)]
    album: Option<AlbumPayload>,
    #[serde(default)]
    album_list2: Option<AlbumListPayload>,
    #[serde(default)]
    random_songs: Option<RandomSongsPayload>,
    #[serde(default)]
    search_result3: Option<SearchResultPayload>,
}

#[derive(Deserialize)]
struct ApiError {
    code: i32,
    message: String,
}

#[derive(Default, Deserialize)]
struct ArtistsPayload {
    #[serde(default)]
    index: Vec<ArtistIndex>,
}

#[derive(Deserialize)]
struct ArtistIndex {
    #[serde(default)]
    artist: Vec<RemoteArtist>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ArtistPayload {
    id: String,
    name: String,
    #[serde(default)]
    album_count: u32,
    #[serde(default)]
    cover_art: Option<String>,
    #[serde(default)]
    album: Vec<RemoteAlbum>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AlbumPayload {
    id: String,
    name: String,
    #[serde(default)]
    artist: Option<String>,
    #[serde(default)]
    artist_id: Option<String>,
    #[serde(default)]
    year: Option<u32>,
    #[serde(default)]
    genre: Option<String>,
    #[serde(default)]
    cover_art: Option<String>,
    #[serde(default)]
    song_count: u32,
    #[serde(default)]
    duration: u64,
    #[serde(default)]
    created: Option<String>,
    #[serde(default)]
    song: Vec<RemoteSong>,
}

#[derive(Default, Deserialize)]
struct AlbumListPayload {
    #[serde(default)]
    album: Vec<RemoteAlbum>,
}

#[derive(Default, Deserialize)]
struct SearchResultPayload {
    #[serde(default)]
    song: Vec<RemoteSong>,
}

#[derive(Default, Deserialize)]
struct RandomSongsPayload {
    #[serde(default)]
    song: Vec<RemoteSong>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteArtist {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub album_count: u32,
    #[serde(default)]
    pub cover_art: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteAlbum {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub artist: Option<String>,
    #[serde(default)]
    pub artist_id: Option<String>,
    #[serde(default)]
    pub year: Option<u32>,
    #[serde(default)]
    pub genre: Option<String>,
    #[serde(default)]
    pub cover_art: Option<String>,
    #[serde(default)]
    pub song_count: u32,
    #[serde(default)]
    pub duration: u64,
    #[serde(default)]
    pub created: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteSong {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub artist: Option<String>,
    #[serde(default)]
    pub artist_id: Option<String>,
    #[serde(default)]
    pub album: Option<String>,
    #[serde(default)]
    pub album_id: Option<String>,
    #[serde(default)]
    pub cover_art: Option<String>,
    #[serde(default = "un_disc")]
    pub disc_number: u32,
    #[serde(default)]
    pub track: u32,
    #[serde(default)]
    pub duration: u64,
}

fn un_disc() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteArtistDetail {
    pub artist: RemoteArtist,
    pub albums: Vec<RemoteAlbum>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteAlbumDetail {
    pub album: RemoteAlbum,
    pub songs: Vec<RemoteSong>,
}

/// Client d'une instance Navidrome / Subsonic.
pub struct SubsonicClient {
    http: reqwest::Client,
    base: Url,
    username: String,
    password: String,
}

impl SubsonicClient {
    pub fn new(base_url: &str, username: &str, password: &str) -> Result<Self, SubsonicError> {
        let trimmed = base_url.trim().trim_end_matches('/');
        let mut base =
            Url::parse(trimmed).map_err(|error| SubsonicError::Decode(error.to_string()))?;

        if !matches!(base.scheme(), "http" | "https") {
            return Err(SubsonicError::Decode(
                "l'URL doit commencer par http:// ou https://".to_string(),
            ));
        }
        if base.host_str().is_none() {
            return Err(SubsonicError::Decode("URL sans hôte".to_string()));
        }

        base.set_query(None);
        base.set_fragment(None);

        let http = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .build()
            .map_err(|error| SubsonicError::Network(error.to_string()))?;

        Ok(Self {
            http,
            base,
            username: username.to_string(),
            password: password.to_string(),
        })
    }

    /// Vérifie que le serveur répond et que les identifiants sont acceptés.
    pub async fn ping(&self) -> Result<(), SubsonicError> {
        self.call("ping", &[]).await?;
        Ok(())
    }

    /// Tous les artistes, dans l'ordre renvoyé par le serveur.
    pub async fn artists(&self) -> Result<Vec<RemoteArtist>, SubsonicError> {
        let response = self.call("getArtists", &[]).await?;
        let payload = response.artists.unwrap_or_default();
        Ok(payload
            .index
            .into_iter()
            .flat_map(|index| index.artist)
            .collect())
    }

    /// Un artiste et ses albums.
    pub async fn artist(&self, id: &str) -> Result<RemoteArtistDetail, SubsonicError> {
        let response = self.call("getArtist", &[("id", id)]).await?;
        let payload = response
            .artist
            .ok_or_else(|| SubsonicError::Decode("artiste absent de la réponse".to_string()))?;

        Ok(RemoteArtistDetail {
            artist: RemoteArtist {
                id: payload.id,
                name: payload.name,
                album_count: payload.album_count,
                cover_art: payload.cover_art,
            },
            albums: payload.album,
        })
    }

    /// Un album et ses morceaux.
    pub async fn album(&self, id: &str) -> Result<RemoteAlbumDetail, SubsonicError> {
        let response = self.call("getAlbum", &[("id", id)]).await?;
        let payload = response
            .album
            .ok_or_else(|| SubsonicError::Decode("album absent de la réponse".to_string()))?;

        Ok(RemoteAlbumDetail {
            album: RemoteAlbum {
                id: payload.id,
                name: payload.name,
                artist: payload.artist,
                artist_id: payload.artist_id,
                year: payload.year,
                genre: payload.genre,
                cover_art: payload.cover_art,
                song_count: payload.song_count,
                duration: payload.duration,
                created: payload.created,
            },
            songs: payload.song,
        })
    }

    /// Morceaux tirés au hasard par le serveur, éventuellement par genre.
    pub async fn random_songs(
        &self,
        genre: Option<&str>,
        limit: u32,
    ) -> Result<Vec<RemoteSong>, SubsonicError> {
        let size = limit.to_string();
        let mut extra = vec![("size", size.as_str())];
        if let Some(genre) = genre {
            extra.push(("genre", genre));
        }

        let response = self.call("getRandomSongs", &extra).await?;
        Ok(response
            .random_songs
            .map(|payload| payload.song)
            .unwrap_or_default())
    }

    /// Catalogue complet des albums, par pages de 500. La boucle s'arrête sur
    /// une page vide, ce qui reste correct même si le serveur plafonne la taille.
    pub async fn all_albums(&self) -> Result<Vec<RemoteAlbum>, SubsonicError> {
        let mut albums = Vec::new();
        let mut offset = 0u32;

        loop {
            let offset_text = offset.to_string();
            let response = self
                .call(
                    "getAlbumList2",
                    &[
                        ("type", "alphabeticalByName"),
                        ("size", "500"),
                        ("offset", &offset_text),
                    ],
                )
                .await?;
            let page = response
                .album_list2
                .map(|payload| payload.album)
                .unwrap_or_default();
            if page.is_empty() {
                break;
            }
            offset = offset.saturating_add(page.len() as u32);
            albums.extend(page);
        }

        Ok(albums)
    }

    /// Recherche de morceaux côté serveur (`search3`).
    pub async fn search_songs(
        &self,
        query: &str,
        limit: u32,
    ) -> Result<Vec<RemoteSong>, SubsonicError> {
        let limit = limit.to_string();
        let response = self
            .call(
                "search3",
                &[
                    ("query", query),
                    ("songCount", &limit),
                    ("artistCount", "0"),
                    ("albumCount", "0"),
                ],
            )
            .await?;

        Ok(response
            .search_result3
            .map(|payload| payload.song)
            .unwrap_or_default())
    }

    /// URL de streaming brute (`format=raw`) : mpv décode le fichier d'origine,
    /// sans transcodage côté serveur.
    pub fn stream_url(&self, song_id: &str) -> String {
        let salt = Uuid::new_v4().simple().to_string();
        self.signed_url("stream", &[("id", song_id), ("format", "raw")], &salt)
            .to_string()
    }

    /// URL de pochette distante.
    pub fn cover_url(&self, cover_id: &str, size: u32) -> String {
        let salt = Uuid::new_v4().simple().to_string();
        self.signed_url(
            "getCoverArt",
            &[("id", cover_id), ("size", &size.to_string())],
            &salt,
        )
        .to_string()
    }

    /// Télécharge une pochette (le cache disque est géré par l'appelant).
    pub async fn cover_art(&self, cover_id: &str, size: u32) -> Result<Vec<u8>, SubsonicError> {
        let response = self
            .http
            .get(self.cover_url(cover_id, size))
            .send()
            .await
            .map_err(|error| SubsonicError::Network(error.to_string()))?;

        if !response.status().is_success() {
            return Err(SubsonicError::Network(format!(
                "HTTP {}",
                response.status()
            )));
        }

        let bytes = response
            .bytes()
            .await
            .map_err(|error| SubsonicError::Network(error.to_string()))?;
        Ok(bytes.to_vec())
    }

    async fn call(&self, method: &str, extra: &[(&str, &str)]) -> Result<Response, SubsonicError> {
        let salt = Uuid::new_v4().simple().to_string();
        let url = self.signed_url(method, extra, &salt);

        let response = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|error| SubsonicError::Network(error.to_string()))?;

        let status = response.status();
        if matches!(status.as_u16(), 401 | 403) {
            return Err(SubsonicError::Unauthorized);
        }
        if !status.is_success() {
            return Err(SubsonicError::Network(format!("HTTP {status}")));
        }

        let envelope: Envelope = response
            .json()
            .await
            .map_err(|error| SubsonicError::Decode(error.to_string()))?;
        let response = envelope.response;

        if response.status != "ok" {
            let error = response.error.unwrap_or(ApiError {
                code: 0,
                message: "statut inconnu".to_string(),
            });
            if error.code == 40 {
                return Err(SubsonicError::Unauthorized);
            }
            return Err(SubsonicError::Api(format!(
                "code {} : {}",
                error.code, error.message
            )));
        }

        Ok(response)
    }

    fn signed_url(&self, method: &str, extra: &[(&str, &str)], salt: &str) -> Url {
        let mut url = self.base.clone();
        let path = format!(
            "{}/rest/{method}.view",
            self.base.path().trim_end_matches('/')
        );
        url.set_path(&path);
        url.set_query(None);

        {
            let mut query = url.query_pairs_mut();
            query.append_pair("u", &self.username);
            query.append_pair("t", &md5_hex(&format!("{}{}", self.password, salt)));
            query.append_pair("s", salt);
            query.append_pair("v", API_VERSION);
            query.append_pair("c", CLIENT_NAME);
            query.append_pair("f", "json");
            for (key, value) in extra {
                query.append_pair(key, value);
            }
        }

        url
    }
}

fn md5_hex(value: &str) -> String {
    let digest = Md5::digest(value.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    fn query_of(url: &Url) -> HashMap<String, String> {
        url.query_pairs()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect()
    }

    #[test]
    fn signe_les_requetes_comme_le_protocole_subsonic() {
        let client =
            SubsonicClient::new("https://nav.example/music/", "vincent", "secret").unwrap();
        let url = client.signed_url("ping", &[], "abc123");

        assert_eq!(url.path(), "/music/rest/ping.view");
        let query = query_of(&url);
        assert_eq!(query.get("u").map(String::as_str), Some("vincent"));
        assert_eq!(query.get("s").map(String::as_str), Some("abc123"));
        assert_eq!(query.get("v").map(String::as_str), Some("1.16.1"));
        assert_eq!(query.get("c").map(String::as_str), Some("Lightdio"));
        assert_eq!(query.get("f").map(String::as_str), Some("json"));
        assert_eq!(
            query.get("t").map(String::as_str),
            Some(md5_hex("secretabc123").as_str())
        );
    }

    #[test]
    fn refuse_une_url_invalide() {
        assert!(SubsonicClient::new("nav.example", "user", "pass").is_err());
        assert!(SubsonicClient::new("ftp://nav.example", "user", "pass").is_err());
        assert!(SubsonicClient::new("   ", "user", "pass").is_err());
    }

    #[test]
    fn le_md5_est_bien_calcule() {
        // Valeur de référence : md5("abc") = 900150983cd24fb0d6963f7d28e17f72.
        assert_eq!(md5_hex("abc"), "900150983cd24fb0d6963f7d28e17f72");
    }

    #[test]
    fn url_de_stream_demande_le_format_brut() {
        let client = SubsonicClient::new("https://nav.example", "vincent", "secret").unwrap();
        let url = Url::parse(&client.stream_url("so1")).unwrap();
        let query = query_of(&url);

        assert_eq!(url.path(), "/rest/stream.view");
        assert_eq!(query.get("id").map(String::as_str), Some("so1"));
        assert_eq!(query.get("format").map(String::as_str), Some("raw"));
    }

    #[test]
    fn decode_un_album_et_ses_morceaux() {
        let raw = r#"{
            "subsonic-response": {
                "status": "ok",
                "album": {
                    "id": "al1", "name": "Démo", "artist": "Artiste", "artistId": "ar1",
                    "year": 2020, "coverArt": "co1", "songCount": 2, "duration": 300,
                    "song": [
                        {"id": "so1", "title": "Un", "artist": "Artiste", "artistId": "ar1",
                         "album": "Démo", "albumId": "al1", "coverArt": "co1",
                         "discNumber": 1, "track": 1, "duration": 150}
                    ]
                }
            }
        }"#;

        let envelope: Envelope = serde_json::from_str(raw).unwrap();
        let album = envelope.response.album.unwrap();
        assert_eq!(album.name, "Démo");
        assert_eq!(album.song_count, 2);
        assert_eq!(album.cover_art.as_deref(), Some("co1"));
        assert_eq!(album.song.len(), 1);
        assert_eq!(album.song[0].title, "Un");
        assert_eq!(album.song[0].disc_number, 1);
    }

    #[test]
    fn decode_les_artistes_par_index() {
        let raw = r#"{
            "subsonic-response": {
                "status": "ok",
                "artists": {
                    "ignoredArticles": "The",
                    "index": [
                        {"name": "A", "artist": [{"id": "ar1", "name": "Artiste", "albumCount": 2}]},
                        {"name": "B", "artist": [{"id": "ar2", "name": "Beta", "albumCount": 1}]}
                    ]
                }
            }
        }"#;

        let envelope: Envelope = serde_json::from_str(raw).unwrap();
        let artists: Vec<RemoteArtist> = envelope
            .response
            .artists
            .unwrap()
            .index
            .into_iter()
            .flat_map(|index| index.artist)
            .collect();
        assert_eq!(artists.len(), 2);
        assert_eq!(artists[0].album_count, 2);
        assert_eq!(artists[1].name, "Beta");
    }

    #[test]
    fn decode_une_liste_d_albums() {
        let raw = r#"{
            "subsonic-response": {
                "status": "ok",
                "albumList2": {
                    "album": [
                        {"id": "al1", "name": "Démo", "artist": "Artiste",
                         "artistId": "ar1", "year": 2024, "genre": "Rock",
                         "coverArt": "co1", "songCount": 2, "duration": 300,
                         "created": "2024-05-12T18:30:00.000Z"}
                    ]
                }
            }
        }"#;

        let envelope: Envelope = serde_json::from_str(raw).unwrap();
        let albums = envelope.response.album_list2.unwrap().album;
        assert_eq!(albums.len(), 1);
        assert_eq!(
            albums[0].created.as_deref(),
            Some("2024-05-12T18:30:00.000Z")
        );
        assert_eq!(albums[0].artist_id.as_deref(), Some("ar1"));
        assert_eq!(albums[0].genre.as_deref(), Some("Rock"));
    }

    /// Petit serveur HTTP d'une seule requête, pour valider le vrai chemin réseau.
    async fn stub(body: &'static str) -> (String, tokio::task::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buffer = [0u8; 4096];
            let read = socket.read(&mut buffer).await.unwrap();
            let request = String::from_utf8_lossy(&buffer[..read]).to_string();

            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            socket.write_all(response.as_bytes()).await.unwrap();
            request
        });

        (format!("http://{address}"), handle)
    }

    /// Répond successivement à plusieurs requêtes et retourne leurs lignes.
    async fn stub_sequence(
        bodies: Vec<&'static str>,
    ) -> (String, tokio::task::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            let mut requests = Vec::new();

            for body in bodies {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut buffer = [0u8; 4096];
                let read = socket.read(&mut buffer).await.unwrap();
                requests.push(String::from_utf8_lossy(&buffer[..read]).to_string());

                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                socket.write_all(response.as_bytes()).await.unwrap();
            }

            requests
        });

        (format!("http://{address}"), handle)
    }

    #[tokio::test]
    async fn parcourt_toutes_les_pages_d_albums() {
        let page = r#"{"subsonic-response":{"status":"ok","albumList2":{"album":[
            {"id":"al1","name":"Un","artist":"A","artistId":"ar1","songCount":1,"duration":60}
        ]}}}"#;
        let empty = r#"{"subsonic-response":{"status":"ok","albumList2":{"album":[]}}}"#;
        let (base, handle) = stub_sequence(vec![page, empty]).await;

        let client = SubsonicClient::new(&base, "vincent", "secret").unwrap();
        let albums = client.all_albums().await.unwrap();
        assert_eq!(albums.len(), 1);

        let requests = handle.await.unwrap();
        assert!(
            requests[0].contains("getAlbumList2.view?"),
            "{:?}",
            requests[0]
        );
        assert!(requests[0].contains("offset=0"), "{:?}", requests[0]);
        assert!(requests[1].contains("offset=1"), "{:?}", requests[1]);
    }

    #[tokio::test]
    async fn recherche_les_morceaux_du_serveur() {
        let (base, handle) = stub(
            r#"{"subsonic-response":{"status":"ok","searchResult3":{"song":[
                {"id":"so1","title":"Trouvé","artist":"Artiste","album":"Album",
                 "duration":120}
            ]}}}"#,
        )
        .await;

        let client = SubsonicClient::new(&base, "vincent", "secret").unwrap();
        let songs = client.search_songs("demo", 5).await.unwrap();
        assert_eq!(songs.len(), 1);
        assert_eq!(songs[0].title, "Trouvé");

        let request = handle.await.unwrap();
        assert!(request.contains("search3.view?"), "{request}");
        assert!(request.contains("query=demo"), "{request}");
        assert!(request.contains("songCount=5"), "{request}");
    }

    #[tokio::test]
    async fn tire_des_morceaux_aleatoires_par_genre() {
        let (base, handle) = stub(
            r#"{"subsonic-response":{"status":"ok","randomSongs":{"song":[
                {"id":"so1","title":"Au hasard","artist":"Artiste","album":"Album",
                 "duration":120}
            ]}}}"#,
        )
        .await;

        let client = SubsonicClient::new(&base, "vincent", "secret").unwrap();
        let songs = client.random_songs(Some("Rock"), 10).await.unwrap();
        assert_eq!(songs.len(), 1);
        assert_eq!(songs[0].title, "Au hasard");

        let request = handle.await.unwrap();
        assert!(request.contains("getRandomSongs.view?"), "{request}");
        assert!(request.contains("genre=Rock"), "{request}");
        assert!(request.contains("size=10"), "{request}");
    }

    #[tokio::test]
    async fn ping_contre_un_serveur_local() {
        let (base, handle) =
            stub(r#"{"subsonic-response":{"status":"ok","version":"1.16.1"}}"#).await;

        let client = SubsonicClient::new(&base, "vincent", "secret").unwrap();
        client.ping().await.unwrap();

        let request = handle.await.unwrap();
        assert!(request.contains("GET /rest/ping.view?"), "{request}");
        assert!(request.contains("u=vincent"), "{request}");
        assert!(request.contains("f=json"), "{request}");
    }

    #[tokio::test]
    async fn identifiants_refuses() {
        let (base, handle) = stub(
            r#"{"subsonic-response":{"status":"failed","error":{"code":40,"message":"Wrong username or password"}}}"#,
        )
        .await;

        let client = SubsonicClient::new(&base, "vincent", "mauvais").unwrap();
        let result = client.ping().await;
        let _ = handle.await;

        assert!(matches!(result, Err(SubsonicError::Unauthorized)));
    }
}
