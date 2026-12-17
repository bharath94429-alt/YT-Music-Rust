use crate::lyrics::{LyricsResult, format_lrc};
use crate::model::{DownloadItem, OfflinePlaylist, Track};
use crate::settings::{DownloadFormat, FileLyricsMode};
use anyhow::{Context, Result};
use lofty::config::WriteOptions;
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::prelude::*;
use lofty::probe::Probe;
use lofty::tag::ItemKey;
use std::path::{Path, PathBuf};

pub fn sanitize_filename(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    out = out.trim().trim_matches('.').to_string();
    if out.is_empty() {
        "track".to_string()
    } else {
        out
    }
}

pub fn load_downloads(path: &Path) -> Vec<DownloadItem> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_downloads(path: &Path, items: &[DownloadItem]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, serde_json::to_string_pretty(items)?)?;
    Ok(())
}

pub fn load_offline_playlists(path: &Path) -> Vec<OfflinePlaylist> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_offline_playlists(path: &Path, lists: &[OfflinePlaylist]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, serde_json::to_string_pretty(lists)?)?;
    Ok(())
}

pub fn target_download_path(
    base_dir: &Path,
    track: &Track,
    playlist_title: Option<&str>,
    folder_per_list: bool,
    format: DownloadFormat,
    is_opus_stream: bool,
) -> PathBuf {
    let dir = if folder_per_list
        && let Some(pl) = playlist_title.filter(|s| !s.is_empty())
    {
        base_dir.join(sanitize_filename(pl))
    } else {
        base_dir.to_path_buf()
    };
    let ext = match (format, is_opus_stream) {
        (DownloadFormat::Opus, true) => "opus",
        _ => "m4a",
    };
    let artist = track.artist_display();
    let stem = if artist.is_empty() {
        sanitize_filename(&track.title)
    } else {
        format!(
            "{} - {}",
            sanitize_filename(&artist),
            sanitize_filename(&track.title)
        )
    };
    dir.join(format!("{stem} [{vid}].{ext}", vid = track.video_id))
}

pub fn tag_downloaded_file(
    file_path: &Path,
    track: &Track,
    cover_bytes: Option<&[u8]>,
    lyrics: Option<&LyricsResult>,
    lyrics_mode: FileLyricsMode,
) -> Result<()> {
    let mut tagged = Probe::open(file_path)
        .context("open downloaded file for tagging")?
        .read()
        .context("parse downloaded audio container")?;

    let tag = match tagged.primary_tag_mut() {
        Some(t) => t,
        None => {
            let tag_type = tagged.primary_tag_type();
            tagged.insert_tag(lofty::tag::Tag::new(tag_type));
            tagged.primary_tag_mut().context("insert primary tag")?
        }
    };

    tag.set_title(track.title.clone());
    let artist = track.artist_display();
    if !artist.is_empty() {
        tag.set_artist(artist);
    }
    if let Some(ref album) = track.album
        && !album.name.is_empty()
    {
        tag.set_album(album.name.clone());
    }
    if let Some(bytes) = cover_bytes {
        let mime = if bytes.starts_with(b"\x89PNG") {
            MimeType::Png
        } else {
            MimeType::Jpeg
        };
        let pic = Picture::unchecked(bytes.to_vec())
            .pic_type(PictureType::CoverFront)
            .mime_type(mime)
            .build();
        tag.push_picture(pic);
    }
    if let Some(lyr) = lyrics
        && lyrics_mode != FileLyricsMode::Off
    {
        let text = match lyrics_mode {
            FileLyricsMode::Timed => format_lrc(lyr),
            FileLyricsMode::Plain => lyr
                .lines
                .iter()
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
            FileLyricsMode::Off => String::new(),
        };
        if !text.is_empty() {
            tag.insert_text(ItemKey::Lyrics, text);
        }
    }
    tagged.save_to_path(file_path, WriteOptions::default())?;
    if file_path.extension().and_then(|e| e.to_str()) == Some("m4a")
        && let Ok(mut mp4_tag) = mp4ameta::Tag::read_from_path(file_path)
    {
        if track.explicit {
            mp4_tag.set_advisory_rating(mp4ameta::AdvisoryRating::Explicit);
        }
        let _ = mp4_tag.write_to_path(file_path);
    }
    Ok(())
}

pub fn remove_download_item(item: &DownloadItem) -> Result<()> {
    let p = Path::new(&item.file_path);
    if p.exists() {
        std::fs::remove_file(p)?;
    }
    Ok(())
}
