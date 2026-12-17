use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TrackKind {
    #[default]
    Song,
    Video,
    PodcastEpisode,
    Upload,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum LikeStatus {
    #[default]
    Indifferent,
    Like,
    Dislike,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ArtistRef {
    pub name: String,
    pub browse_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AlbumRef {
    pub name: String,
    pub browse_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Track {
    pub video_id: String,
    pub title: String,
    pub artists: Vec<ArtistRef>,
    pub album: Option<AlbumRef>,
    pub duration_ms: Option<u64>,
    pub thumbnail_url: Option<String>,
    pub kind: TrackKind,
    pub explicit: bool,
    pub like_status: LikeStatus,
    pub set_video_id: Option<String>,
    pub counterpart_video_id: Option<String>,
    pub playlist_id: Option<String>,
    pub added_by: Option<String>,
    pub views_text: Option<String>,
    pub local_path: Option<String>,
    pub audio_only: bool,
}

impl Track {
    pub fn artist_display(&self) -> String {
        if self.artists.is_empty() {
            String::new()
        } else {
            self.artists
                .iter()
                .map(|a| a.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct BrowseCard {
    pub title: String,
    pub subtitle: String,
    pub browse_id: Option<String>,
    pub video_id: Option<String>,
    pub playlist_id: Option<String>,
    pub thumbnail_url: Option<String>,
    pub page_type: Option<String>,
    pub explicit: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct HomeShelf {
    pub title: String,
    pub strapline: Option<String>,
    pub items: Vec<BrowseCard>,
    pub songs: Vec<Track>,
    pub more_browse_id: Option<String>,
    pub is_speed_dial: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct HomePage {
    pub chips: Vec<MoodChip>,
    pub shelves: Vec<HomeShelf>,
    pub continuation: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct MoodChip {
    pub title: String,
    pub params: String,
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CollectionPage {
    pub browse_id: String,
    pub playlist_id: Option<String>,
    pub title: String,
    pub subtitle: String,
    pub description: Option<String>,
    pub thumbnail_url: Option<String>,
    pub author: Option<ArtistRef>,
    pub year: Option<String>,
    pub track_count_text: Option<String>,
    pub duration_text: Option<String>,
    pub is_editable: bool,
    pub is_album: bool,
    pub is_liked_playlist: bool,
    pub privacy: Option<String>,
    pub tracks: Vec<Track>,
    pub continuation: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ArtistPage {
    pub browse_id: String,
    pub name: String,
    pub description: Option<String>,
    pub subscriber_count: Option<String>,
    pub monthly_listeners: Option<String>,
    pub subscribed: bool,
    pub channel_id: Option<String>,
    pub thumbnail_url: Option<String>,
    pub shuffle_params: Option<(String, String)>,
    pub radio_params: Option<(String, String)>,
    pub top_songs: Vec<Track>,
    pub shelves: Vec<HomeShelf>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SearchResults {
    pub query: String,
    pub top_result: Option<BrowseCard>,
    pub top_track: Option<Track>,
    pub songs: Vec<Track>,
    pub videos: Vec<Track>,
    pub albums: Vec<BrowseCard>,
    pub artists: Vec<BrowseCard>,
    pub playlists: Vec<BrowseCard>,
    pub community_playlists: Vec<BrowseCard>,
    pub podcasts: Vec<BrowseCard>,
    pub episodes: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ChannelInfo {
    pub name: String,
    pub handle: Option<String>,
    pub page_id: Option<String>,
    pub avatar_url: Option<String>,
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AccountState {
    pub signed_in: bool,
    pub account_name: Option<String>,
    pub avatar_url: Option<String>,
    pub selected_channel_id: Option<String>,
    pub channels: Vec<ChannelInfo>,
    pub visitor_data: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SongComment {
    pub id: String,
    pub author: String,
    pub author_thumb: Option<String>,
    pub text: String,
    pub published_text: String,
    pub likes_text: String,
    pub is_liked: bool,
    pub reply_count: u32,
    pub reply_continuation: Option<String>,
    pub replies: Vec<SongComment>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SponsorSegment {
    pub start_secs: f64,
    pub end_secs: f64,
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AudioStreamSelection {
    pub url: String,
    pub mime_type: String,
    pub bitrate: u64,
    pub itag: u32,
    pub is_hls: bool,
    pub is_opus: bool,
    pub loudness_db: Option<f32>,
    pub content_length: Option<u64>,
    pub duration_ms: Option<u64>,
    pub hls_fallback_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct DownloadItem {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    pub file_path: String,
    pub cover_path: Option<String>,
    pub format: String,
    pub bytes: u64,
    pub from_playlist_ids: Vec<String>,
    pub liked_auto: bool,
    pub explicit: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct OfflinePlaylist {
    pub playlist_id: String,
    pub title: String,
    pub thumbnail_url: Option<String>,
    pub video_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct RecognizedSong {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub cover_url: Option<String>,
    pub shazam_url: Option<String>,
    pub matched_track: Option<Track>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum JamOrder {
    #[default]
    AsAdded,
    ByListener,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct JamMember {
    pub id: String,
    pub name: String,
    pub is_host: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct JamState {
    pub connected: bool,
    pub reconnecting: bool,
    pub code: Option<String>,
    pub is_host: bool,
    pub allow_add: bool,
    pub allow_control: bool,
    pub order: JamOrder,
    pub members: Vec<JamMember>,
    pub error: Option<String>,
}
