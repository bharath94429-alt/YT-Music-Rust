use crate::model::RecognizedSong;
use anyhow::{Result, anyhow};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use crc32fast_compat::crc32;
use realfft::RealFftPlanner;
use serde_json::json;
use uuid::Uuid;

pub const SHAZAM_SAMPLE_RATE: u32 = 16_000;

mod crc32fast_compat {
    pub fn crc32(bytes: &[u8]) -> u32 {
        let mut crc: u32 = 0xFFFF_FFFF;
        for &b in bytes {
            crc ^= u32::from(b);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        !crc
    }
}

/// Builds a Shazam v1 acoustic signature URI (`data:audio/vnd.shazam.sig;base64,...`) from mono 16kHz PCM samples.
pub fn build_shazam_signature_uri(samples_16khz: &[f32]) -> Result<(String, u64)> {
    if samples_16khz.len() < 16_000 {
        return Err(anyhow!("recognize-nothing-playing"));
    }
    let duration_ms = (samples_16khz.len() as u64 * 1000) / u64::from(SHAZAM_SAMPLE_RATE);

    const FFT_SIZE: usize = 2048;
    const HOP_SIZE: usize = 128;
    let mut planner = RealFftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(FFT_SIZE);
    let mut hann = vec![0.0f32; FFT_SIZE];
    for (i, w) in hann.iter_mut().enumerate() {
        *w = 0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / (FFT_SIZE - 1) as f32).cos());
    }

    let bands: [(usize, usize, u32); 4] = [
        (32, 64, 0x6003_0040),
        (64, 128, 0x6003_0041),
        (128, 256, 0x6003_0042),
        (256, 512, 0x6003_0043),
    ];

    let mut band_peaks: [Vec<(u32, u16, u16)>; 4] = Default::default();
    let mut in_buf = vec![0.0f32; FFT_SIZE];
    let mut spectrum = fft.make_output_vec();

    let mut pos = 0usize;
    let mut stripe = 0u32;
    while pos + FFT_SIZE <= samples_16khz.len() {
        for i in 0..FFT_SIZE {
            in_buf[i] = samples_16khz[pos + i] * hann[i];
        }
        let _ = fft.process(&mut in_buf, &mut spectrum);
        for (bi, &(lo, hi, _)) in bands.iter().enumerate() {
            let mut best_bin = lo;
            let mut best_mag = 0.0f32;
            for (k, c) in spectrum[lo..hi].iter().enumerate() {
                let mag = c.norm_sqr();
                if mag > best_mag {
                    best_mag = mag;
                    best_bin = lo + k;
                }
            }
            if best_mag > 1e-4 && stripe % 4 == 0 {
                let amp_u16 = (best_mag.sqrt() * 256.0).clamp(1.0, 65535.0) as u16;
                let freq_bin = (best_bin as u16) * 64;
                band_peaks[bi].push((stripe, amp_u16, freq_bin));
            }
        }
        pos += HOP_SIZE;
        stripe += 1;
    }

    // Assemble Shazam raw signature frame
    let mut body = Vec::new();
    for (bi, peaks) in band_peaks.iter().enumerate() {
        if peaks.is_empty() {
            continue;
        }
        let mut chunk = Vec::new();
        let mut prev_stripe = 0u32;
        for &(s, amp, fbin) in peaks.iter().take(256) {
            let delta = s.saturating_sub(prev_stripe).min(255) as u8;
            prev_stripe = s;
            chunk.push(delta);
            chunk.extend_from_slice(&amp.to_le_bytes());
            chunk.extend_from_slice(&fbin.to_le_bytes());
        }
        body.extend_from_slice(&bands[bi].2.to_le_bytes());
        body.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
        body.extend_from_slice(&chunk);
    }

    let mut header = vec![0u8; 48];
    header[0..4].copy_from_slice(&0xCAFE_2580u32.to_le_bytes());
    header[8..12].copy_from_slice(&((body.len() + 48) as u32).to_le_bytes());
    header[12..16].copy_from_slice(&0x9411_9C00u32.to_le_bytes());
    header[24..28].copy_from_slice(&((3u32 << 27) | (samples_16khz.len() as u32 / 128)).to_le_bytes());
    header[28..32].copy_from_slice(&((15u32 << 19) | 0x40000).to_le_bytes());
    header[32..36].copy_from_slice(&0x4000_0000u32.to_le_bytes());
    header[36..40].copy_from_slice(&(body.len() as u32 + 8).to_le_bytes());

    let mut full = header;
    full.extend_from_slice(&body);
    let crc = crc32(&full[8..]);
    full[4..8].copy_from_slice(&crc.to_le_bytes());

    let b64 = STANDARD.encode(&full);
    Ok((format!("data:audio/vnd.shazam.sig;base64,{b64}"), duration_ms))
}

pub async fn identify_with_shazam(
    client: &reqwest::Client,
    samples_16khz: &[f32],
) -> Result<Option<RecognizedSong>> {
    let (sig_uri, sample_ms) = build_shazam_signature_uri(samples_16khz)?;
    let uuid_a = Uuid::new_v4().to_string().to_uppercase();
    let uuid_b = Uuid::new_v4().to_string().to_uppercase();
    let url = format!(
        "https://amp.shazam.com/discovery/v5/en/US/android/-/tag/{uuid_a}/{uuid_b}?sync=true&webv3=true&sampling=true&connected=&shazamapiversion=v3&sharehub=true&video=v3"
    );
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let payload = json!({
        "geolocation": {
            "altitude": 300,
            "latitude": 45.0,
            "longitude": 2.0
        },
        "signature": {
            "samplems": sample_ms,
            "timestamp": now_ms,
            "uri": sig_uri,
        },
        "timestamp": now_ms,
        "timezone": "Europe/Paris"
    });
    let resp = client
        .post(url)
        .header("User-Agent", "Dalvik/2.1.0 (Linux; U; Android 6.0.1; SM-G920F Build/MMB29K)")
        .header("Content-Language", "en_US")
        .json(&payload)
        .send()
        .await?;
    if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Err(anyhow!("Shazam rate limited"));
    }
    let val: serde_json::Value = resp.json().await?;
    let Some(track) = val.get("track") else {
        return Ok(None);
    };
    let title = track["title"].as_str().unwrap_or("").to_string();
    let artist = track["subtitle"].as_str().unwrap_or("").to_string();
    if title.is_empty() {
        return Ok(None);
    }
    let cover_url = track["images"]["coverarthq"]
        .as_str()
        .or_else(|| track["images"]["coverart"].as_str())
        .map(str::to_string);
    let album = track["sections"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|s| s["metadata"].as_array())
        .and_then(|m| m.iter().find(|x| x["title"].as_str() == Some("Album")))
        .and_then(|x| x["text"].as_str())
        .map(str::to_string);
    Ok(Some(RecognizedSong {
        title,
        artist,
        album,
        cover_url,
        shazam_url: track["url"].as_str().map(str::to_string),
        matched_track: None,
    }))
}

/// Computes the 24 log-spaced audio meter levels [0.0..=1.0] matching FUN_10033f000 in ytm-rs binary
/// (FFT 2048, bands log-spaced from 60 Hz to min(sample_rate/2, 12000 Hz)).
pub fn compute_24_band_meter(samples: &[f32], sample_rate: f32) -> [f32; 24] {
    const FFT_SIZE: usize = 2048;
    if samples.len() < FFT_SIZE || sample_rate <= 120.0 {
        return [0.0; 24];
    }
    let slice = &samples[samples.len() - FFT_SIZE..];
    let mut planner = RealFftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(FFT_SIZE);
    let mut in_buf = Vec::with_capacity(FFT_SIZE);
    for (i, &s) in slice.iter().enumerate() {
        let w = 0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / (FFT_SIZE - 1) as f32).cos());
        in_buf.push(s * w);
    }
    let mut spec = fft.make_output_vec();
    let _ = fft.process(&mut in_buf, &mut spec);

    let f_max = (sample_rate * 0.5).min(12_000.0);
    let bin_hz = sample_rate / FFT_SIZE as f32;
    let max_bin = spec.len().saturating_sub(1);
    let mut out = [0.0f32; 24];

    for (band, slot) in out.iter_mut().enumerate() {
        let lo_f = 60.0 * (f_max / 60.0).powf(band as f32 / 24.0);
        let hi_f = 60.0 * (f_max / 60.0).powf((band + 1) as f32 / 24.0);
        let lo = ((lo_f / bin_hz) as usize).clamp(1, max_bin);
        let hi = ((hi_f / bin_hz).ceil() as usize).max(lo + 1).min(spec.len());
        let mut peak = 0.0f32;
        for c in &spec[lo..hi] {
            peak = peak.max(c.re.hypot(c.im));
        }
        let scaled = (peak * 0.001_953_125).max(1e-9);
        let db = 20.0 * scaled.log10();
        *slot = ((db + 90.0) / 90.0).clamp(0.0, 1.0);
    }
    out
}
