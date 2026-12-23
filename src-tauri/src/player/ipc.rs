//! Client JSON IPC de mpv : une commande par ligne, une réponse/événement par ligne.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::{Mutex, mpsc, oneshot};
use tokio::task::JoinHandle;

use crate::error::AppError;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub struct MpvResponse {
    pub error: String,
    pub data: Value,
}

/// Ce que mpv nous envoie sans qu'on l'ait demandé.
#[derive(Debug, Clone)]
pub enum MpvEvent {
    /// Événement nommé : `start-file`, `file-loaded`, `end-file`, `shutdown`…
    Event { name: String, data: Value },
    /// Changement d'une propriété observée via `observe_property`.
    Property { name: String, data: Value },
}

#[derive(Clone)]
pub struct MpvClient {
    tx: mpsc::UnboundedSender<String>,
    pending: Arc<Mutex<HashMap<u64, oneshot::Sender<MpvResponse>>>>,
    next_id: Arc<AtomicU64>,
}

impl MpvClient {
    /// Prend le contrôle d'un flux déjà connecté au socket IPC de mpv.
    ///
    /// Une tâche écrit les commandes, une autre lit les réponses et événements.
    /// `events` reçoit tout ce que mpv pousse (le canal est unbounded : jamais de blocage
    /// du lecteur, même si le consommateur est lent).
    pub fn spawn<S>(stream: S, events: mpsc::UnboundedSender<MpvEvent>) -> (Self, JoinHandle<()>)
    where
        S: AsyncRead + AsyncWrite + Send + 'static,
    {
        let (mut reader, mut writer) = tokio::io::split(stream);
        let pending: Arc<Mutex<HashMap<u64, oneshot::Sender<MpvResponse>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();

        tokio::spawn(async move {
            while let Some(line) = rx.recv().await {
                if writer.write_all(line.as_bytes()).await.is_err() {
                    break;
                }
                if writer.write_all(b"\n").await.is_err() {
                    break;
                }
                if writer.flush().await.is_err() {
                    break;
                }
            }
        });

        let reader_pending = Arc::clone(&pending);
        let reader_task = tokio::spawn(async move {
            // `lines()` gère les trames partielles : on ne traite qu'à la fin de ligne.
            let mut lines = BufReader::new(&mut reader).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let Ok(value) = serde_json::from_str::<Value>(&line) else {
                    log::debug!("mpv : trame illisible ignorée");
                    continue;
                };

                if let Some(id) = value.get("request_id").and_then(Value::as_u64) {
                    let response = MpvResponse {
                        error: value
                            .get("error")
                            .and_then(Value::as_str)
                            .unwrap_or("unknown")
                            .to_string(),
                        data: value.get("data").cloned().unwrap_or(Value::Null),
                    };
                    if let Some(tx) = reader_pending.lock().await.remove(&id) {
                        let _ = tx.send(response);
                    }
                    continue;
                }

                let Some(name) = value.get("event").and_then(Value::as_str) else {
                    continue;
                };

                let event = if name == "property-change" {
                    MpvEvent::Property {
                        name: value
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                        data: value.get("data").cloned().unwrap_or(Value::Null),
                    }
                } else {
                    MpvEvent::Event {
                        name: name.to_string(),
                        data: value.clone(),
                    }
                };

                if events.send(event).is_err() {
                    break;
                }
            }

            // Flux fermé : on libère les appelants en attente.
            for (_, tx) in reader_pending.lock().await.drain() {
                let _ = tx.send(MpvResponse {
                    error: "disconnected".to_string(),
                    data: Value::Null,
                });
            }
        });

        let client = Self {
            tx,
            pending,
            next_id: Arc::new(AtomicU64::new(1)),
        };
        (client, reader_task)
    }

    /// Envoie une commande sans attendre de réponse (`quit`, par exemple).
    pub fn send(&self, command: Vec<Value>) -> Result<(), AppError> {
        let payload = json!({ "command": command }).to_string();
        self.tx
            .send(payload)
            .map_err(|_| AppError::Mpv("connexion fermée".to_string()))
    }

    /// Envoie une commande brute (`["loadfile", "/chemin"]`) et attend la réponse.
    pub async fn request(&self, command: Vec<Value>) -> Result<Value, AppError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.pending.lock().await.insert(id, tx);

        let payload = json!({ "command": command, "request_id": id }).to_string();
        if self.tx.send(payload).is_err() {
            self.pending.lock().await.remove(&id);
            return Err(AppError::Mpv("connexion fermée".to_string()));
        }

        match tokio::time::timeout(REQUEST_TIMEOUT, rx).await {
            Ok(Ok(response)) if response.error == "success" => Ok(response.data),
            Ok(Ok(response)) => Err(AppError::Mpv(response.error)),
            Ok(Err(_)) => Err(AppError::Mpv("réponse perdue".to_string())),
            Err(_) => {
                self.pending.lock().await.remove(&id);
                Err(AppError::Mpv("délai dépassé".to_string()))
            }
        }
    }

    /// Raccourci : `command("set_property", vec![json!("pause"), json!(true)])`.
    pub async fn command(&self, name: &str, args: Vec<Value>) -> Result<Value, AppError> {
        let mut command = Vec::with_capacity(args.len() + 1);
        command.push(json!(name));
        command.extend(args);
        self.request(command).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    /// Faux mpv : répond à chaque requête et émet un événement.
    async fn fake_mpv(mut stream: tokio::io::DuplexStream) {
        let mut line = String::new();
        {
            let mut reader = BufReader::new(&mut stream);
            reader.read_line(&mut line).await.unwrap();
        }

        let request: Value = serde_json::from_str(&line).unwrap();
        let id = request["request_id"].as_u64().unwrap();
        assert_eq!(request["command"][0], "get_property");

        let reply = format!("{{\"request_id\":{id},\"error\":\"success\",\"data\":42}}\n");
        stream.write_all(reply.as_bytes()).await.unwrap();
        stream
            .write_all(b"{\"event\":\"file-loaded\"}\n")
            .await
            .unwrap();
        stream
            .write_all(b"{\"event\":\"property-change\",\"name\":\"pause\",\"data\":true}\n")
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn commande_et_reponse() {
        let (client_stream, server_stream) = tokio::io::duplex(4096);
        let (events_tx, _events_rx) = mpsc::unbounded_channel();
        let (client, _reader) = MpvClient::spawn(client_stream, events_tx);

        tokio::spawn(fake_mpv(server_stream));

        let data = client
            .command("get_property", vec![json!("volume")])
            .await
            .unwrap();
        assert_eq!(data, json!(42));
    }

    #[tokio::test]
    async fn evenements_transmis() {
        let (client_stream, server_stream) = tokio::io::duplex(4096);
        let (events_tx, mut events_rx) = mpsc::unbounded_channel();
        let (client, _reader) = MpvClient::spawn(client_stream, events_tx);

        tokio::spawn(fake_mpv(server_stream));

        // On consomme la réponse, puis les deux événements.
        let _ = client.command("get_property", vec![json!("volume")]).await;

        let first = events_rx.recv().await.unwrap();
        match first {
            MpvEvent::Event { name, .. } => assert_eq!(name, "file-loaded"),
            other => panic!("événement inattendu : {other:?}"),
        }

        let second = events_rx.recv().await.unwrap();
        match second {
            MpvEvent::Property { name, data } => {
                assert_eq!(name, "pause");
                assert_eq!(data, json!(true));
            }
            other => panic!("événement inattendu : {other:?}"),
        }
    }

    #[tokio::test]
    async fn erreur_mpv_remontee() {
        let (client_stream, mut server_stream) = tokio::io::duplex(4096);
        let (events_tx, _events_rx) = mpsc::unbounded_channel();
        let (client, _reader) = MpvClient::spawn(client_stream, events_tx);

        tokio::spawn(async move {
            let mut line = String::new();
            {
                let mut reader = BufReader::new(&mut server_stream);
                reader.read_line(&mut line).await.unwrap();
            }
            let request: Value = serde_json::from_str(&line).unwrap();
            let id = request["request_id"].as_u64().unwrap();
            let reply = format!("{{\"request_id\":{id},\"error\":\"property not found\"}}\n");
            server_stream.write_all(reply.as_bytes()).await.unwrap();
        });

        let error = client
            .command("set_property", vec![json!("nope"), json!(1)])
            .await
            .unwrap_err();
        assert!(error.to_string().contains("property not found"));
    }
}
