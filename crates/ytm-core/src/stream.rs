use crate::hls::{demux_ts_audio, parse_m3u8, pick_best_audio_variant};
use crate::model::{AudioStreamSelection, Track};
use anyhow::{Context, Result, anyhow};
use reqwest::header::RANGE;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// Computes deterministic SHA-256 cache file key for a stream or cover image.
pub fn cache_key_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn cached_audio_path(cache_dir: &Path, video_id: &str, ext: &str) -> PathBuf {
    let digest = cache_key_hex(video_id);
    cache_dir.join("audio").join(format!("{digest}.{ext}"))
}

/// Downloads an audio stream via HTTP range chunks (or HLS segments if `.m3u8`) into memory.
pub async fn download_audio_bytes(
    client: &reqwest::Client,
    stream: &AudioStreamSelection,
    hls_url: Option<&str>,
    max_chunk_bytes: usize,
) -> Result<Vec<u8>> {
    let mut range_err = None;
    if !stream.url.is_empty() {
        match fetch_range_stream(client, &stream.url, stream.content_length, max_chunk_bytes).await {
            Ok(bytes) if !bytes.is_empty() => return Ok(bytes),
            Ok(_) => range_err = Some(anyhow!("empty stream response")),
            Err(e) => range_err = Some(e),
        }
    }
    if let Some(m3u8) = hls_url.or(stream.hls_fallback_url.as_deref()) {
        return fetch_hls_audio(client, m3u8).await;
    }
    Err(range_err.unwrap_or_else(|| anyhow!("no playable audio stream available")))
}

fn cdn_user_agent(url: &str) -> &'static str {
    if url.contains("c=IOS_PRODUCER") {
        "com.google.ios.youtubeproducer/0.147.945 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)"
    } else if url.contains("c=IOS") {
        "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)"
    } else if url.contains("c=ANDROID_VR") {
        "com.google.android.apps.youtube.vr.pico/1.73.21 (Linux; U; Android 10; A8110 Build/QKQ1) gzip"
    } else if url.contains("c=WEB_REMIX") || url.contains("c=WEB") {
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
    } else {
        "com.google.android.apps.youtube.music/7.29.52 (Linux; U; Android 14) gzip"
    }
}

fn append_range_query(url: &str, start: u64, end: u64) -> String {
    let sep = if url.contains('?') { '&' } else { '?' };
    format!("{url}{sep}range={start}-{end}")
}

pub async fn fetch_range_stream(
    client: &reqwest::Client,
    url: &str,
    content_length: Option<u64>,
    chunk_bytes: usize,
) -> Result<Vec<u8>> {
    let ua = cdn_user_agent(url);
    let is_web = url.contains("c=WEB");
    let use_query_range = url.contains("googlevideo.com");
    let chunk = chunk_bytes.max(512 * 1024) as u64;
    if let Some(total) = content_length
        && total > chunk
    {
        let mut out = Vec::with_capacity(total as usize);
        let mut start = 0u64;
        while start < total {
            let end = (start + chunk - 1).min(total - 1);
            let target = if use_query_range {
                append_range_query(url, start, end)
            } else {
                url.to_string()
            };
            let mut req = client.get(&target).header("User-Agent", ua);
            if !use_query_range {
                req = req.header(RANGE, format!("bytes={start}-{end}"));
            }
            if is_web {
                req = req
                    .header("Origin", "https://music.youtube.com")
                    .header("Referer", "https://music.youtube.com/");
            }
            let resp = req.send().await?.error_for_status()?;
            let bytes = resp.bytes().await?;
            if bytes.is_empty() {
                break;
            }
            out.extend_from_slice(&bytes);
            start += bytes.len() as u64;
        }
        return Ok(out);
    }

    let mut req = client.get(url).header("User-Agent", ua);
    if is_web {
        req = req
            .header("Origin", "https://music.youtube.com")
            .header("Referer", "https://music.youtube.com/");
    }
    let resp = req.send().await?.error_for_status()?;
    Ok(resp.bytes().await?.to_vec())
}

pub async fn fetch_hls_audio(client: &reqwest::Client, master_url: &str) -> Result<Vec<u8>> {
    let ua = cdn_user_agent(master_url);
    let text = client
        .get(master_url)
        .header("User-Agent", ua)
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let parsed = parse_m3u8(master_url, &text)?;
    let segments = if !parsed.variants.is_empty() {
        let best = pick_best_audio_variant(&parsed.variants)
            .ok_or_else(|| anyhow!("no audio variant in HLS master"))?;
        let media_text = client
            .get(&best.uri)
            .header("User-Agent", ua)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        parse_m3u8(&best.uri, &media_text)?.segments
    } else {
        parsed.segments
    };

    let mut out = Vec::new();
    let mut fetched_init: Option<String> = None;
    for seg in segments {
        if let Some(ref init_uri) = seg.init_uri
            && fetched_init.as_deref() != Some(init_uri.as_str())
        {
            let init_bytes = client
                .get(init_uri)
                .header("User-Agent", ua)
                .send()
                .await?
                .error_for_status()?
                .bytes()
                .await?;
            out.extend_from_slice(&init_bytes);
            fetched_init = Some(init_uri.clone());
        }
        let seg_bytes = client
            .get(&seg.uri)
            .header("User-Agent", ua)
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?;
        if crate::hls::check_ts_sync(&seg_bytes) {
            if let Ok(demuxed) = demux_ts_audio(&seg_bytes) {
                out.extend_from_slice(&demuxed);
                continue;
            }
        }
        out.extend_from_slice(&seg_bytes);
    }
    if out.is_empty() {
        return Err(anyhow!("empty HLS audio stream"));
    }
    Ok(out)
}

/// Validates and decodes raw Opus packet frames using rusty-opus (`OPUS_APPLICATION_AUDIO`).
pub fn decode_opus_packets(sample_rate: u32, channels: u8, packets: &[&[u8]]) -> Result<Vec<f32>> {
    use rusty_opus::OpusDecoder;
    let sr = match sample_rate {
        8000 | 12000 | 16000 | 24000 | 48000 => sample_rate as i32,
        _ => 48000,
    };
    let ch = if channels <= 1 { 1usize } else { 2usize };
    let mut dec = OpusDecoder::new(sr, ch).map_err(|e| anyhow!("opus decoder init: {e:?}"))?;
    let max_frame_samples = (sr as usize * 120) / 1000;
    let mut out = Vec::new();
    let mut frame_buf = vec![0.0f32; max_frame_samples * ch];
    for pkt in packets {
        let n = dec
            .decode(pkt, max_frame_samples, &mut frame_buf)
            .map_err(|e| anyhow!("opus decode: {e:?}"))?;
        if ch == 1 {
            for &s in &frame_buf[..n] {
                out.push(s);
                out.push(s);
            }
        } else {
            out.extend_from_slice(&frame_buf[..n * 2]);
        }
    }
    Ok(out)
}

/// Computes whether a cached/offline file matches a track locally or should stream from network.
pub fn resolve_local_track_bytes(track: &Track, cache_dir: Option<&Path>) -> Option<(Vec<u8>, &'static str)> {
    if let Some(ref local) = track.local_path
        && let Ok(bytes) = std::fs::read(local)
    {
        let ext = Path::new(local)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("m4a");
        let kind = match ext {
            "opus" | "webm" => "webm",
            "mp3" => "mp3",
            "flac" => "flac",
            "wav" => "wav",
            "ogg" => "ogg",
            _ => "m4a",
        };
        return Some((bytes, kind));
    }
    if let Some(dir) = cache_dir {
        for ext in ["m4a", "webm", "opus", "mp3"] {
            let p = cached_audio_path(dir, &track.video_id, ext);
            if let Ok(bytes) = std::fs::read(&p) {
                return Some((bytes, ext));
            }
        }
    }
    None
}

pub fn save_cached_audio(cache_dir: &Path, video_id: &str, ext: &str, bytes: &[u8]) -> Result<PathBuf> {
    let p = cached_audio_path(cache_dir, video_id, ext);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).context("create audio cache dir")?;
    }
    std::fs::write(&p, bytes).context("write cached audio")?;
    Ok(p)
}
