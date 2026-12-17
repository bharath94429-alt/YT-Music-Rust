use crate::scrobble::QueuedPlay;
use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const LASTFM_API_URL: &str = "https://ws.audioscrobbler.com/2.0/";
pub const LASTFM_AUTH_URL: &str = "https://www.last.fm/api/auth/";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LastFmCredentials {
    pub api_key: String,
    pub api_secret: String,
    pub session_key: Option<String>,
    pub username: Option<String>,
}

pub fn build_lastfm_auth_url(api_key: &str, token: &str) -> String {
    format!("{LASTFM_AUTH_URL}?api_key={api_key}&token={token}")
}

/// Computes `api_sig = md5(concat_sorted(k, v) + api_secret)` per Last.fm API v2 spec.
pub fn sign_lastfm_params(params: &BTreeMap<String, String>, api_secret: &str) -> String {
    let mut buf = String::new();
    for (k, v) in params {
        if k == "format" || k == "callback" {
            continue;
        }
        buf.push_str(k);
        buf.push_str(v);
    }
    buf.push_str(api_secret);
    md5_hex(buf.as_bytes())
}

pub async fn get_token(client: &reqwest::Client, creds: &LastFmCredentials) -> Result<String> {
    if creds.api_key.is_empty() || creds.api_secret.is_empty() {
        return Err(anyhow!("Last.fm API key not configured"));
    }
    let mut params = BTreeMap::new();
    params.insert("api_key".into(), creds.api_key.clone());
    params.insert("method".into(), "auth.getToken".into());
    let sig = sign_lastfm_params(&params, &creds.api_secret);
    params.insert("api_sig".into(), sig);
    params.insert("format".into(), "json".into());

    let val: serde_json::Value = client
        .post(LASTFM_API_URL)
        .form(&params)
        .send()
        .await?
        .json()
        .await?;
    if let Some(err) = val.get("message").and_then(|m| m.as_str()) {
        return Err(anyhow!("Last.fm error: {err}"));
    }
    val["token"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| anyhow!("Last.fm auth.getToken returned no token"))
}

pub async fn get_session(
    client: &reqwest::Client,
    creds: &LastFmCredentials,
    token: &str,
) -> Result<(String, String)> {
    let mut params = BTreeMap::new();
    params.insert("api_key".into(), creds.api_key.clone());
    params.insert("method".into(), "auth.getSession".into());
    params.insert("token".into(), token.to_string());
    let sig = sign_lastfm_params(&params, &creds.api_secret);
    params.insert("api_sig".into(), sig);
    params.insert("format".into(), "json".into());

    let val: serde_json::Value = client
        .post(LASTFM_API_URL)
        .form(&params)
        .send()
        .await?
        .json()
        .await?;
    if let Some(err) = val.get("message").and_then(|m| m.as_str()) {
        return Err(anyhow!("Last.fm error: {err}"));
    }
    let key = val["session"]["key"]
        .as_str()
        .ok_or_else(|| anyhow!("settings-lastfm-not-allowed"))?
        .to_string();
    let user = val["session"]["name"]
        .as_str()
        .unwrap_or("Last.fm")
        .to_string();
    Ok((key, user))
}

pub async fn update_now_playing(
    client: &reqwest::Client,
    creds: &LastFmCredentials,
    play: &QueuedPlay,
) -> Result<()> {
    let sk = creds
        .session_key
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow!("Last.fm not signed in"))?;
    let mut params = BTreeMap::new();
    params.insert("api_key".into(), creds.api_key.clone());
    params.insert("artist".into(), play.artist.clone());
    params.insert("method".into(), "track.updateNowPlaying".into());
    params.insert("sk".into(), sk.to_string());
    params.insert("track".into(), play.title.clone());
    if let Some(ref album) = play.album
        && !album.is_empty()
    {
        params.insert("album".into(), album.clone());
    }
    if let Some(dur) = play.duration_secs {
        params.insert("duration".into(), dur.to_string());
    }
    let sig = sign_lastfm_params(&params, &creds.api_secret);
    params.insert("api_sig".into(), sig);
    params.insert("format".into(), "json".into());

    let resp: serde_json::Value = client
        .post(LASTFM_API_URL)
        .form(&params)
        .send()
        .await?
        .json()
        .await?;
    if let Some(err) = resp.get("message").and_then(|m| m.as_str()) {
        return Err(anyhow!("Last.fm error: {err}"));
    }
    Ok(())
}

pub async fn scrobble_plays(
    client: &reqwest::Client,
    creds: &LastFmCredentials,
    plays: &[QueuedPlay],
) -> Result<usize> {
    if plays.is_empty() {
        return Ok(0);
    }
    let sk = creds
        .session_key
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow!("Last.fm not signed in"))?;
    let mut accepted = 0usize;
    for chunk in plays.chunks(50) {
        let mut params = BTreeMap::new();
        params.insert("api_key".into(), creds.api_key.clone());
        params.insert("method".into(), "track.scrobble".into());
        params.insert("sk".into(), sk.to_string());
        for (i, play) in chunk.iter().enumerate() {
            params.insert(format!("artist[{i}]"), play.artist.clone());
            params.insert(format!("track[{i}]"), play.title.clone());
            params.insert(format!("timestamp[{i}]"), play.listened_at.to_string());
            if let Some(ref album) = play.album
                && !album.is_empty()
            {
                params.insert(format!("album[{i}]"), album.clone());
            }
            if let Some(dur) = play.duration_secs {
                params.insert(format!("duration[{i}]"), dur.to_string());
            }
        }
        let sig = sign_lastfm_params(&params, &creds.api_secret);
        params.insert("api_sig".into(), sig);
        params.insert("format".into(), "json".into());

        let resp: serde_json::Value = client
            .post(LASTFM_API_URL)
            .form(&params)
            .send()
            .await?
            .json()
            .await?;
        if let Some(err) = resp.get("message").and_then(|m| m.as_str()) {
            return Err(anyhow!("Last.fm error: {err}"));
        }
        accepted += chunk.len();
    }
    Ok(accepted)
}

/// Pure-Rust RFC 1321 MD5 digest returning 32 lowercase hex chars.
pub fn md5_hex(input: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
        5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
        0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
        0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
        0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
        0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
        0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
    ];

    let mut msg = input.to_vec();
    let orig_bit_len = (input.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&orig_bit_len.to_le_bytes());

    let (mut a0, mut b0, mut c0, mut d0) = (0x6745_2301u32, 0xefcd_ab89u32, 0x98ba_dcfeu32, 0x1032_5476u32);
    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for (i, w) in m.iter_mut().enumerate() {
            *w = u32::from_le_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            let sum = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(S[i]));
            a = temp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut digest = [0u8; 16];
    digest[0..4].copy_from_slice(&a0.to_le_bytes());
    digest[4..8].copy_from_slice(&b0.to_le_bytes());
    digest[8..12].copy_from_slice(&c0.to_le_bytes());
    digest[12..16].copy_from_slice(&d0.to_le_bytes());
    hex::encode(digest)
}
