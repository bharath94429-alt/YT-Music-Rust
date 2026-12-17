use crate::model::SponsorSegment;
use anyhow::Result;
use serde::Deserialize;
use url::Url;

pub const DEFAULT_CATEGORIES: &[&str] = &["music_offtopic", "sponsor", "selfpromo", "interaction"];

#[derive(Debug, Deserialize)]
struct ApiSegment {
    segment: [f64; 2],
    category: String,
    #[serde(rename = "actionType")]
    action_type: Option<String>,
}

pub async fn fetch_skip_segments(
    client: &reqwest::Client,
    video_id: &str,
) -> Result<Vec<SponsorSegment>> {
    let cats = serde_json::to_string(DEFAULT_CATEGORIES)?;
    let mut url = Url::parse("https://sponsor.ajay.app/api/skipSegments")?;
    url.query_pairs_mut()
        .append_pair("videoID", video_id)
        .append_pair("categories", &cats);
    let resp = client.get(url).send().await?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(Vec::new());
    }
    let raw: Vec<ApiSegment> = resp.error_for_status()?.json().await?;
    let mut out: Vec<SponsorSegment> = raw
        .into_iter()
        .filter(|s| s.action_type.as_deref().unwrap_or("skip") == "skip")
        .filter(|s| s.segment[1] > s.segment[0])
        .map(|s| SponsorSegment {
            start_secs: s.segment[0],
            end_secs: s.segment[1],
            category: s.category,
        })
        .collect();
    Ok(merge_overlapping_segments(&mut out))
}

/// Sorts and merges overlapping or nearly-adjacent skip segments (`gap <= 0.1s`).
pub fn merge_overlapping_segments(segments: &mut [SponsorSegment]) -> Vec<SponsorSegment> {
    if segments.is_empty() {
        return Vec::new();
    }
    segments.sort_by(|a, b| a.start_secs.total_cmp(&b.start_secs));
    let mut merged: Vec<SponsorSegment> = Vec::with_capacity(segments.len());
    for seg in segments.iter() {
        if let Some(last) = merged.last_mut()
            && seg.start_secs <= last.end_secs + 0.1
        {
            if seg.end_secs > last.end_secs {
                last.end_secs = seg.end_secs;
            }
            continue;
        }
        merged.push(seg.clone());
    }
    merged
}

pub fn active_skip_target(segments: &[SponsorSegment], pos_secs: f64) -> Option<f64> {
    segments
        .iter()
        .find(|s| pos_secs >= s.start_secs && pos_secs + 0.15 < s.end_secs)
        .map(|s| s.end_secs)
}
