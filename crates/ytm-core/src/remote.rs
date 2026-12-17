use anyhow::Result;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

pub const DEFAULT_REMOTE_PORT: u16 = 28473;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RemoteSnapshot {
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum RemoteAction {
    Toggle,
    Play,
    Pause,
    Next,
    Prev,
    SeekMs { position_ms: u64 },
    Volume { value: f32 },
}

pub fn parse_http_action(request_line_and_body: &str) -> Option<RemoteAction> {
    let first = request_line_and_body.lines().next()?;
    let path = first.split_whitespace().nth(1)?;
    match path {
        "/toggle" => Some(RemoteAction::Toggle),
        "/play" => Some(RemoteAction::Play),
        "/pause" => Some(RemoteAction::Pause),
        "/next" => Some(RemoteAction::Next),
        "/prev" => Some(RemoteAction::Prev),
        p if p.starts_with("/seek?ms=") => {
            let ms = p.trim_start_matches("/seek?ms=").parse().ok()?;
            Some(RemoteAction::SeekMs { position_ms: ms })
        }
        p if p.starts_with("/volume?v=") => {
            let v: f32 = p.trim_start_matches("/volume?v=").parse().ok()?;
            Some(RemoteAction::Volume {
                value: v.clamp(0.0, 1.0),
            })
        }
        _ => None,
    }
}

pub async fn start_remote_server(
    port: u16,
    snapshot: Arc<RwLock<RemoteSnapshot>>,
    cmd_tx: mpsc::UnboundedSender<RemoteAction>,
) -> Result<u16> {
    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    let bound_port = listener.local_addr()?.port();

    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let snap = Arc::clone(&snapshot);
            let tx = cmd_tx.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 2048];
                let Ok(n) = sock.read(&mut buf).await else {
                    return;
                };
                if n == 0 {
                    return;
                }
                let req = String::from_utf8_lossy(&buf[..n]);
                if let Some(action) = parse_http_action(&req) {
                    let _ = tx.send(action);
                    let resp = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{\"ok\":true}";
                    let _ = sock.write_all(resp.as_bytes()).await;
                    return;
                }
                let body = serde_json::to_string(&*snap.read()).unwrap_or_else(|_| "{}".to_string());
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            });
        }
    });

    Ok(bound_port)
}
