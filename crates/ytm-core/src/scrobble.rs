use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueuedPlay {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_secs: Option<u64>,
    pub listened_at: u64,
}

pub fn load_queue(path: &Path) -> Vec<QueuedPlay> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_queue(path: &Path, queue: &[QueuedPlay]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, serde_json::to_string(queue)?)?;
    Ok(())
}

pub async fn listenbrainz_validate_token(
    client: &reqwest::Client,
    server_base: &str,
    token: &str,
) -> Result<String> {
    let base = normalize_lb_server(server_base)?;
    let url = format!("{base}/validate-token");
    let resp = client
        .get(url)
        .header("Authorization", format!("Token {token}"))
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!("invalid ListenBrainz token"));
    }
    let val: serde_json::Value = resp.json().await?;
    if !val["valid"].as_bool().unwrap_or(false) {
        return Err(anyhow!("ListenBrainz didn't accept that token"));
    }
    Ok(val["user_name"]
        .as_str()
        .unwrap_or("ListenBrainz")
        .to_string())
}

pub async fn listenbrainz_submit(
    client: &reqwest::Client,
    server_base: &str,
    token: &str,
    listen_type: &str, // "playing_now" | "single"
    play: &QueuedPlay,
) -> Result<()> {
    let base = normalize_lb_server(server_base)?;
    let url = format!("{base}/submit-listens");
    let mut track_metadata = json!({
        "artist_name": play.artist,
        "track_name": play.title,
    });
    if let Some(ref album) = play.album {
        track_metadata["release_name"] = json!(album);
    }
    if let Some(dur) = play.duration_secs {
        track_metadata["additional_info"] = json!({
            "duration": dur,
            "media_player": "ytm-rs",
            "submission_client": "ytm-rs",
            "submission_client_version": "0.4.2",
        });
    }
    let item = if listen_type == "playing_now" {
        json!({ "track_metadata": track_metadata })
    } else {
        json!({
            "listened_at": play.listened_at,
            "track_metadata": track_metadata,
        })
    };
    let body = json!({
        "listen_type": listen_type,
        "payload": [item],
    });
    let resp = client
        .post(url)
        .header("Authorization", format!("Token {token}"))
        .json(&body)
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!("ListenBrainz HTTP {}", resp.status()));
    }
    Ok(())
}

pub fn normalize_lb_server(input: &str) -> Result<String> {
    let trimmed = input.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Ok("https://api.listenbrainz.org/1".to_string());
    }
    let parsed = url::Url::parse(trimmed)?;
    if parsed.scheme() != "https" && parsed.scheme() != "http" {
        return Err(anyhow!("invalid ListenBrainz URL scheme"));
    }
    if trimmed.ends_with("/1") {
        Ok(trimmed.to_string())
    } else {
        Ok(format!("{trimmed}/1"))
    }
}
