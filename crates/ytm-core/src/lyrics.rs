use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use url::Url;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum LyricSyncType {
    Syllable,
    Word,
    Line,
    #[default]
    Unsynced,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct LyricWord {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    pub is_background: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct LyricLine {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    pub words: Vec<LyricWord>,
    pub background_text: Option<String>,
    pub romanized: Option<String>,
    pub translated: Option<String>,
    pub agent: Option<String>,
    pub song_part: Option<String>,
    pub is_instrumental: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct LyricsResult {
    pub source: String,
    pub sync_type: LyricSyncType,
    pub lines: Vec<LyricLine>,
    pub songwriters: Vec<String>,
    pub submitter: Option<String>,
    pub original_retimed: bool,
}

/// Parses standard LRC (`[mm:ss.xx]line`) and enhanced LRC (`<mm:ss.xx>word`).
pub fn parse_lrc(lrc: &str, source: &str) -> LyricsResult {
    let mut lines: Vec<LyricLine> = Vec::new();
    let mut has_word_tags = false;

    for raw in lrc.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Skip metadata tags like [ar:...], [ti:...], [by:...]
        if trimmed.starts_with('[')
            && let Some(close) = trimmed.find(']')
        {
            let tag = &trimmed[1..close];
            if let Some(start_ms) = parse_lrc_timestamp(tag) {
                let body = trimmed[close + 1..].trim();
                let (plain, words) = parse_enhanced_lrc_words(body, start_ms);
                if !words.is_empty() {
                    has_word_tags = true;
                }
                let is_instrumental = plain.is_empty() || plain == "♪" || plain == "...";
                lines.push(LyricLine {
                    start_ms,
                    end_ms: start_ms.saturating_add(4000),
                    text: plain,
                    words,
                    is_instrumental,
                    ..Default::default()
                });
            }
        }
    }

    lines.sort_by_key(|l| l.start_ms);
    for i in 0..lines.len() {
        if i + 1 < lines.len() {
            lines[i].end_ms = lines[i + 1].start_ms.max(lines[i].start_ms);
        }
        // Fill last word end_ms from line end_ms if provisional
        let line_end = lines[i].end_ms;
        if let Some(last_w) = lines[i].words.last_mut()
            && last_w.end_ms <= last_w.start_ms
        {
            last_w.end_ms = line_end.max(last_w.start_ms + 250);
        }
    }

    let sync_type = if lines.is_empty() {
        LyricSyncType::Unsynced
    } else if has_word_tags {
        LyricSyncType::Word
    } else {
        LyricSyncType::Line
    };

    LyricsResult {
        source: source.to_string(),
        sync_type,
        lines,
        ..Default::default()
    }
}

pub fn parse_plain_lyrics(text: &str, source: &str) -> LyricsResult {
    let lines = text
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .map(|text| LyricLine {
            text,
            ..Default::default()
        })
        .collect();
    LyricsResult {
        source: source.to_string(),
        sync_type: LyricSyncType::Unsynced,
        lines,
        ..Default::default()
    }
}

pub fn parse_lrc_timestamp(tag: &str) -> Option<u64> {
    let (min_str, rest) = tag.trim().split_once(':')?;
    let mins: u64 = min_str.parse().ok()?;
    let (sec_str, frac_str) = match rest.split_once('.').or_else(|| rest.split_once(':')) {
        Some((s, f)) => (s, f),
        None => (rest, "0"),
    };
    let secs: u64 = sec_str.parse().ok()?;
    let ms: u64 = match frac_str.len() {
        0 => 0,
        1 => frac_str.parse::<u64>().ok()? * 100,
        2 => frac_str.parse::<u64>().ok()? * 10,
        _ => frac_str[..3].parse::<u64>().ok()?,
    };
    Some(mins * 60_000 + secs * 1_000 + ms)
}

fn parse_enhanced_lrc_words(body: &str, line_start_ms: u64) -> (String, Vec<LyricWord>) {
    let mut words = Vec::new();
    let mut plain = String::new();
    let mut cur_start = line_start_ms;
    let mut idx = 0;
    let bytes = body.as_bytes();
    let mut saw_tag = false;

    while idx < bytes.len() {
        if bytes[idx] == b'<'
            && let Some(rel_end) = body[idx + 1..].find('>')
        {
            let tag = &body[idx + 1..idx + 1 + rel_end];
            if let Some(ts) = parse_lrc_timestamp(tag) {
                saw_tag = true;
                if let Some(prev) = words.last_mut() {
                    let prev_w: &mut LyricWord = prev;
                    prev_w.end_ms = ts.max(prev_w.start_ms);
                }
                cur_start = ts;
                idx += rel_end + 2;
                continue;
            }
        }
        let next_tag = body[idx..].find('<').map(|p| idx + p).unwrap_or(body.len());
        let chunk = &body[idx..next_tag];
        if !chunk.is_empty() {
            plain.push_str(chunk);
            if saw_tag {
                words.push(LyricWord {
                    start_ms: cur_start,
                    end_ms: cur_start,
                    text: chunk.to_string(),
                    is_background: false,
                });
            }
        }
        idx = next_tag;
    }

    if !saw_tag {
        words.clear();
        (body.to_string(), words)
    } else {
        (plain.trim().to_string(), words)
    }
}

/// Parses Better Lyrics / Apple Music TTML (`<tt ...>`) including word/syllable spans, agents, and songwriters.
pub fn parse_ttml(xml: &str, source: &str) -> Result<LyricsResult> {
    let doc = roxmltree::Document::parse(xml)?;
    let mut lines = Vec::new();
    let mut songwriters = Vec::new();
    let mut has_syllable = false;

    for node in doc.descendants() {
        let tag = node.tag_name().name();
        if tag == "songwriter"
            && let Some(t) = node.text()
        {
            let name = t.trim();
            if !name.is_empty() {
                songwriters.push(name.to_string());
            }
        } else if tag == "p" {
            let begin = node.attribute("begin").and_then(parse_ttml_time).unwrap_or(0);
            let end = node
                .attribute("end")
                .and_then(parse_ttml_time)
                .unwrap_or(begin + 3000);
            let agent = node
                .attributes()
                .find(|a| a.name() == "agent")
                .map(|a| a.value().to_string());
            let song_part = node
                .attributes()
                .find(|a| a.name() == "songPart")
                .map(|a| a.value().to_string());

            let mut text = String::new();
            let mut bg_text = String::new();
            let mut romanized = None;
            let mut translated = None;
            let mut words = Vec::new();

            for child in node.children() {
                if child.is_text() {
                    if let Some(t) = child.text() {
                        text.push_str(t);
                    }
                    continue;
                }
                if child.tag_name().name() != "span" {
                    continue;
                }
                let role = child
                    .attributes()
                    .find(|a| a.name() == "role")
                    .map(|a| a.value())
                    .unwrap_or("");
                if role == "x-roman" {
                    let r: String = child.descendants().filter_map(|d| d.text()).collect();
                    if !r.trim().is_empty() {
                        romanized = Some(r.trim().to_string());
                    }
                    continue;
                }
                if role == "x-translation" {
                    let tr: String = child.descendants().filter_map(|d| d.text()).collect();
                    if !tr.trim().is_empty() {
                        translated = Some(tr.trim().to_string());
                    }
                    continue;
                }
                let is_bg = role == "x-bg";
                let wb = child.attribute("begin").and_then(parse_ttml_time);
                let we = child.attribute("end").and_then(parse_ttml_time);
                let wtxt: String = child.descendants().filter_map(|d| d.text()).collect();
                if is_bg {
                    bg_text.push_str(&wtxt);
                } else {
                    text.push_str(&wtxt);
                }
                if let (Some(s), Some(e)) = (wb, we) {
                    has_syllable = true;
                    words.push(LyricWord {
                        start_ms: s,
                        end_ms: e,
                        text: wtxt,
                        is_background: is_bg,
                    });
                }
            }

            let trimmed = text.trim().to_string();
            let is_instrumental = trimmed.is_empty() && bg_text.trim().is_empty();
            lines.push(LyricLine {
                start_ms: begin,
                end_ms: end.max(begin),
                text: trimmed,
                words,
                background_text: if bg_text.trim().is_empty() {
                    None
                } else {
                    Some(bg_text.trim().to_string())
                },
                romanized,
                translated,
                agent,
                song_part,
                is_instrumental,
            });
        }
    }

    let sync_type = if lines.is_empty() {
        LyricSyncType::Unsynced
    } else if has_syllable {
        LyricSyncType::Syllable
    } else {
        LyricSyncType::Line
    };

    Ok(LyricsResult {
        source: source.to_string(),
        sync_type,
        lines,
        songwriters,
        ..Default::default()
    })
}

pub fn parse_ttml_time(raw: &str) -> Option<u64> {
    let s = raw.trim();
    if let Some(secs_str) = s.strip_suffix('s') {
        let secs: f64 = secs_str.parse().ok()?;
        return Some((secs * 1000.0).round() as u64);
    }
    let parts: Vec<&str> = s.split(':').collect();
    match parts.len() {
        1 => {
            let secs: f64 = parts[0].parse().ok()?;
            Some((secs * 1000.0).round() as u64)
        }
        2 => {
            let m: u64 = parts[0].parse().ok()?;
            let sec: f64 = parts[1].parse().ok()?;
            Some(m * 60_000 + (sec * 1000.0).round() as u64)
        }
        3 => {
            let h: u64 = parts[0].parse().ok()?;
            let m: u64 = parts[1].parse().ok()?;
            let sec: f64 = parts[2].parse().ok()?;
            Some(h * 3_600_000 + m * 60_000 + (sec * 1000.0).round() as u64)
        }
        _ => None,
    }
}

/// Applies the user's global timing offset and sync-kind-specific trim to a lyric timestamp query.
pub fn adjusted_playback_ms(
    playback_ms: u64,
    sync_type: LyricSyncType,
    global_offset_ms: i32,
    word_trim_ms: i32,
    line_trim_ms: i32,
    per_song_offset_ms: i32,
) -> u64 {
    let trim = match sync_type {
        LyricSyncType::Syllable | LyricSyncType::Word => word_trim_ms,
        LyricSyncType::Line => line_trim_ms,
        LyricSyncType::Unsynced => 0,
    };
    let total_shift = i64::from(global_offset_ms) + i64::from(trim) + i64::from(per_song_offset_ms);
    (playback_ms as i64 - total_shift).max(0) as u64
}

pub fn format_lrc(result: &LyricsResult) -> String {
    let mut out = String::new();
    for line in &result.lines {
        if result.sync_type == LyricSyncType::Unsynced {
            out.push_str(&line.text);
            out.push('\n');
        } else {
            let m = line.start_ms / 60_000;
            let s = (line.start_ms % 60_000) / 1000;
            let cs = (line.start_ms % 1000) / 10;
            out.push_str(&format!("[{m:02}:{s:02}.{cs:02}]{}\n", line.text));
        }
    }
    out
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrclibEntry {
    plain_lyrics: Option<String>,
    synced_lyrics: Option<String>,
}

#[derive(Debug, Deserialize)]
struct UnisonResponse {
    ttml: Option<String>,
    lrc: Option<String>,
    plain: Option<String>,
    submitter: Option<String>,
}

pub async fn fetch_lyrics(
    client: &reqwest::Client,
    title: &str,
    artist: &str,
    album: Option<&str>,
    duration_secs: Option<u64>,
    providers_order: &[String],
    cache_dir: Option<&Path>,
    video_id: Option<&str>,
) -> Option<LyricsResult> {
    if let (Some(dir), Some(vid)) = (cache_dir, video_id)
        && let Some(cached) = load_cached_lyrics(dir, vid)
    {
        return Some(cached);
    }

    for provider in providers_order {
        let found = match provider.as_str() {
            "LRCLIB" => fetch_lrclib(client, title, artist, album, duration_secs).await,
            "BLyrics" | "Unison" => fetch_unison(client, title, artist, album, duration_secs).await,
            "NetEase" => fetch_netease(client, title, artist).await,
            _ => None,
        };
        if let Some(res) = found {
            if let (Some(dir), Some(vid)) = (cache_dir, video_id) {
                let _ = save_cached_lyrics(dir, vid, &res);
            }
            return Some(res);
        }
    }
    None
}

async fn fetch_lrclib(
    client: &reqwest::Client,
    title: &str,
    artist: &str,
    album: Option<&str>,
    duration_secs: Option<u64>,
) -> Option<LyricsResult> {
    let mut url = Url::parse("https://lrclib.net/api/get").ok()?;
    {
        let mut q = url.query_pairs_mut();
        q.append_pair("track_name", title);
        q.append_pair("artist_name", artist);
        if let Some(a) = album.filter(|s| !s.is_empty()) {
            q.append_pair("album_name", a);
        }
        if let Some(d) = duration_secs {
            q.append_pair("duration", &d.to_string());
        }
    }
    let resp = client
        .get(url)
        .header("User-Agent", "ytm-rs/0.4.2 (https://github.com/grapedjuice/ytm-rs)")
        .send()
        .await
        .ok()?;
    if resp.status().is_success()
        && let Ok(entry) = resp.json::<LrclibEntry>().await
    {
        if let Some(synced) = entry.synced_lyrics.filter(|s| !s.trim().is_empty()) {
            return Some(parse_lrc(&synced, "LRCLIB"));
        }
        if let Some(plain) = entry.plain_lyrics.filter(|s| !s.trim().is_empty()) {
            return Some(parse_plain_lyrics(&plain, "LRCLIB"));
        }
    }

    // Fallback to search endpoint
    let mut search = Url::parse("https://lrclib.net/api/search").ok()?;
    {
        let mut q = search.query_pairs_mut();
        q.append_pair("track_name", title);
        q.append_pair("artist_name", artist);
    }
    let list = client
        .get(search)
        .header("User-Agent", "ytm-rs/0.4.2 (https://github.com/grapedjuice/ytm-rs)")
        .send()
        .await
        .ok()?
        .json::<Vec<LrclibEntry>>()
        .await
        .ok()?;
    for item in list {
        if let Some(synced) = item.synced_lyrics.filter(|s| !s.trim().is_empty()) {
            return Some(parse_lrc(&synced, "LRCLIB"));
        }
        if let Some(plain) = item.plain_lyrics.filter(|s| !s.trim().is_empty()) {
            return Some(parse_plain_lyrics(&plain, "LRCLIB"));
        }
    }
    None
}

async fn fetch_unison(
    client: &reqwest::Client,
    title: &str,
    artist: &str,
    album: Option<&str>,
    duration_secs: Option<u64>,
) -> Option<LyricsResult> {
    let primary = std::env::var("YTM_LYRICS_SERVER")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "https://ytm-rs-lyrics.grapedjuice.workers.dev/".to_string());
    let endpoints = [
        primary.as_str(),
        "https://unison.betterlyrics.org/lyrics",
    ];
    for base in endpoints {
        let Ok(mut url) = Url::parse(base) else { continue };
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("title", title);
            q.append_pair("artist", artist);
            if let Some(a) = album.filter(|s| !s.is_empty()) {
                q.append_pair("album", a);
            }
            if let Some(d) = duration_secs {
                q.append_pair("duration", &d.to_string());
            }
        }
        let Ok(resp) = client
            .get(url)
            .header("User-Agent", "ytm-rs/0.4.2 (+https://github.com/grapedjuice/ytm-rs)")
            .send()
            .await
        else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(body) = resp.text().await else { continue };
        if body.trim_start().starts_with('<') {
            if let Ok(r) = parse_ttml(&body, "Unison") {
                return Some(r);
            }
        } else if let Ok(parsed) = serde_json::from_str::<UnisonResponse>(&body) {
            if let Some(ttml) = parsed.ttml
                && let Ok(mut r) = parse_ttml(&ttml, "Unison")
            {
                r.submitter = parsed.submitter;
                return Some(r);
            }
            if let Some(lrc) = parsed.lrc {
                let mut r = parse_lrc(&lrc, "Unison");
                r.submitter = parsed.submitter;
                return Some(r);
            }
            if let Some(plain) = parsed.plain {
                let mut r = parse_plain_lyrics(&plain, "Unison");
                r.submitter = parsed.submitter;
                return Some(r);
            }
        }
    }
    None
}

async fn fetch_netease(
    client: &reqwest::Client,
    title: &str,
    artist: &str,
) -> Option<LyricsResult> {
    let query = format!("{title} {artist}");
    let mut search = Url::parse("https://music.163.com/api/cloudsearch/pc")
        .or_else(|_| Url::parse("https://music.163.com/api/search/get/web"))
        .ok()?;
    search
        .query_pairs_mut()
        .append_pair("s", &query)
        .append_pair("type", "1")
        .append_pair("limit", "5");
    let resp = client
        .post(search)
        .header("Referer", "https://music.163.com")
        .header("User-Agent", "Mozilla/5.0")
        .send()
        .await
        .ok()?
        .json::<serde_json::Value>()
        .await
        .ok()?;
    let song_id = resp["result"]["songs"]
        .as_array()?
        .first()?["id"]
        .as_u64()?;
    let mut lyr_url = Url::parse("https://music.163.com/api/song/lyric").ok()?;
    lyr_url
        .query_pairs_mut()
        .append_pair("id", &song_id.to_string())
        .append_pair("lv", "1")
        .append_pair("tv", "1")
        .append_pair("rv", "1")
        .append_pair("yv", "1");
    let lyr = client
        .get(lyr_url)
        .header("Referer", "https://music.163.com")
        .header("User-Agent", "Mozilla/5.0")
        .send()
        .await
        .ok()?
        .json::<serde_json::Value>()
        .await
        .ok()?;
    let raw_lrc = lyr["lrc"]["lyric"].as_str().filter(|s| !s.trim().is_empty())?;
    let mut result = parse_lrc(raw_lrc, "NetEase");
    if let Some(tlyric) = lyr["tlyric"]["lyric"].as_str() {
        let tr = parse_lrc(tlyric, "NetEase");
        attach_secondary_lines(&mut result.lines, &tr.lines, false);
    }
    if let Some(romalrc) = lyr["romalrc"]["lyric"].as_str() {
        let rm = parse_lrc(romalrc, "NetEase");
        attach_secondary_lines(&mut result.lines, &rm.lines, true);
    }
    Some(result)
}

fn attach_secondary_lines(primary: &mut [LyricLine], secondary: &[LyricLine], is_roman: bool) {
    let by_ms: HashMap<u64, &str> = secondary
        .iter()
        .map(|l| (l.start_ms / 100, l.text.as_str()))
        .collect();
    for line in primary {
        let key = line.start_ms / 100;
        if let Some(&val) = by_ms.get(&key).or_else(|| by_ms.get(&(key + 1)))
            && !val.is_empty()
        {
            if is_roman {
                line.romanized = Some(val.to_string());
            } else {
                line.translated = Some(val.to_string());
            }
        }
    }
}

pub async fn translate_lines(
    client: &reqwest::Client,
    lines: &[String],
    target_lang: &str,
) -> Result<Vec<String>> {
    if lines.is_empty() {
        return Ok(Vec::new());
    }
    let joined = lines.join("\n");
    let mut url = Url::parse("https://clients5.google.com/translate_a/single")?;
    url.query_pairs_mut()
        .append_pair("client", "dict-chrome-ex")
        .append_pair("sl", "auto")
        .append_pair("tl", target_lang)
        .append_pair("dt", "t")
        .append_pair("q", &joined);
    let val: serde_json::Value = client
        .get(url)
        .header("User-Agent", "Mozilla/5.0")
        .send()
        .await?
        .json()
        .await?;
    let mut out = String::new();
    if let Some(segs) = val.get(0).and_then(|v| v.as_array()) {
        for seg in segs {
            if let Some(s) = seg.get(0).and_then(|v| v.as_str()) {
                out.push_str(s);
            }
        }
    }
    if out.is_empty() {
        return Err(anyhow!("empty translation response"));
    }
    Ok(out.lines().map(|s| s.to_string()).collect())
}

fn load_cached_lyrics(dir: &Path, video_id: &str) -> Option<LyricsResult> {
    let p = dir.join(format!("{video_id}.json"));
    let raw = std::fs::read_to_string(p).ok()?;
    serde_json::from_str(&raw).ok()
}

fn save_cached_lyrics(dir: &Path, video_id: &str, result: &LyricsResult) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    let p = dir.join(format!("{video_id}.json"));
    std::fs::write(p, serde_json::to_string(result)?)?;
    Ok(())
}
