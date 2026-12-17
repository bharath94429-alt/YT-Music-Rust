use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpotifyTrackItem {
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub duration_ms: u64,
    pub is_local: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpotifyPlaylistInfo {
    pub id: String,
    pub name: String,
    pub total: usize,
    pub tracks: Vec<SpotifyTrackItem>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum TransferMatchStatus {
    Matched,
    NeedsReview,
    NotFound,
    Skipped,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferTrackMatch {
    pub source: SpotifyTrackItem,
    pub status: TransferMatchStatus,
    pub matched_video_id: Option<String>,
    pub matched_title: Option<String>,
    pub matched_artist: Option<String>,
    pub score: f32,
}

/// Validates and extracts a Spotify playlist ID from an `open.spotify.com/playlist/<id>` URL.
pub fn parse_spotify_playlist_url(input: &str) -> Result<String> {
    let url = Url::parse(input.trim()).map_err(|_| anyhow!("not a spotify link"))?;
    if url.host_str() != Some("open.spotify.com") {
        return Err(anyhow!("not an open.spotify.com link"));
    }
    let segs: Vec<&str> = url.path_segments().map(|s| s.collect()).unwrap_or_default();
    if segs.len() >= 2 && segs[0] == "playlist" && !segs[1].is_empty() {
        return Ok(segs[1].to_string());
    }
    Err(anyhow!("not a Spotify playlist link"))
}

/// Scores how closely a candidate YouTube Music track matches a Spotify track (0.0..=1.0).
pub fn score_track_match(
    sp_title: &str,
    sp_artist: &str,
    sp_duration_ms: u64,
    yt_title: &str,
    yt_artist: &str,
    yt_duration_ms: Option<u64>,
) -> f32 {
    let norm = |s: &str| -> String {
        s.to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() || c.is_whitespace() { c } else { ' ' })
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let st = norm(sp_title);
    let yt = norm(yt_title);
    let sa = norm(sp_artist);
    let ya = norm(yt_artist);

    let title_score = if st == yt {
        1.0
    } else if yt.contains(&st) || st.contains(&yt) {
        0.82
    } else {
        token_overlap(&st, &yt) * 0.75
    };

    let artist_score = if sa.is_empty() || ya.is_empty() {
        0.5
    } else if sa == ya || ya.contains(&sa) || sa.contains(&ya) {
        1.0
    } else {
        token_overlap(&sa, &ya)
    };

    let dur_score = match yt_duration_ms {
        Some(yd) if sp_duration_ms > 0 => {
            let diff_ms = sp_duration_ms.abs_diff(yd);
            if diff_ms <= 3_000 {
                1.0
            } else if diff_ms <= 10_000 {
                0.75
            } else if diff_ms <= 25_000 {
                0.4
            } else {
                0.1
            }
        }
        _ => 0.7,
    };

    (title_score * 0.5 + artist_score * 0.35 + dur_score * 0.15).clamp(0.0, 1.0)
}

fn token_overlap(a: &str, b: &str) -> f32 {
    let ta: Vec<&str> = a.split_whitespace().collect();
    let tb: Vec<&str> = b.split_whitespace().collect();
    if ta.is_empty() || tb.is_empty() {
        return 0.0;
    }
    let hits = ta.iter().filter(|t| tb.contains(t)).count();
    hits as f32 / ta.len().max(tb.len()) as f32
}

/// Computes RFC 6238 HMAC-SHA1 TOTP (6 digits, 30s period) used for Spotify web-player tokens.
pub fn generate_spotify_totp(secret: &[u8], unix_secs: u64) -> Result<String> {
    use hmac::{Hmac, Mac};
    use sha1::Sha1;
    type HmacSha1 = Hmac<Sha1>;
    let counter = unix_secs / 30;
    let mut mac =
        HmacSha1::new_from_slice(secret).map_err(|e| anyhow!("invalid HMAC secret: {e}"))?;
    mac.update(&counter.to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let offset = (hash[19] & 0x0f) as usize;
    let bin_code = ((u32::from(hash[offset]) & 0x7f) << 24)
        | (u32::from(hash[offset + 1]) << 16)
        | (u32::from(hash[offset + 2]) << 8)
        | u32::from(hash[offset + 3]);
    Ok(format!("{:06}", bin_code % 1_000_000))
}
