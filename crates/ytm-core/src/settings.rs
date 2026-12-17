use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

pub const APP_VERSION: &str = "0.4.2";
pub const SETTINGS_FILE_MAGIC: &str = "ytm-rs settings";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum AppearanceMode {
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum NormalizationMode {
    Off,
    #[default]
    Normal,
    Quiet,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CrossfadeStyle {
    Linear,
    #[default]
    Smooth,
    BassSwap,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CrossfeedStrength {
    #[default]
    Off,
    Light,
    Medium,
    Strong,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ReverbRoom {
    #[default]
    Room,
    Hall,
    BigHall,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum DownloadFormat {
    #[default]
    Aac,
    Opus,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum FileLyricsMode {
    #[default]
    Timed,
    Plain,
    Off,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProxyMode {
    #[default]
    System,
    Off,
    Custom,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum EqPreset {
    #[default]
    Flat,
    BassBoost,
    TrebleBoost,
    Vocal,
    Rock,
    Pop,
    Electronic,
    Acoustic,
    Classical,
    LateNight,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // Account & Content
    pub language: Option<String>,
    pub content_language: String,
    pub content_country: String,
    pub hide_explicit: bool,
    pub show_podcasts: bool,
    pub show_comments: bool,
    pub restricted_mode: bool,
    pub hidden_home_sections: Vec<String>,

    // Song ratings
    pub ratings_player_button: bool,
    pub ratings_list_icons: bool,
    pub ratings_dim_disliked: bool,
    pub ratings_skip_disliked: bool,
    pub ratings_dislike_notices: bool,
    pub ratings_unlike_notices: bool,
    pub ratings_safe_likes: bool,

    // Playback
    pub autoplay: bool,
    pub pick_up_queue: bool,
    pub resume_on_open: bool,
    pub shuffle_unplayed_albums: bool,
    pub smart_shuffle: bool,
    pub gapless: bool,
    pub crossfade: bool,
    pub crossfade_secs: f32,
    pub crossfade_style: CrossfadeStyle,
    pub crossfade_on_skip: bool,
    pub skip_silence: bool,
    pub keep_screen_on: bool,

    // Sound & EQ
    pub volume: f32,
    pub muted: bool,
    pub normalization: NormalizationMode,
    pub logarithmic_volume: bool,
    pub volume_step: f32,
    pub fade_on_pause: bool,
    pub high_quality_audio: bool,
    pub output_device_name: Option<String>,
    pub headphone_crossfeed: CrossfeedStrength,
    pub mono_audio: bool,
    pub balance: f32,
    pub eq_enabled: bool,
    pub eq_preset: EqPreset,
    pub eq_bands_db: [f32; 10],
    pub eq_prevent_clipping: bool,

    // Speed & Effects (reset to normal on startup per en.ftl, persisted if user adjusts)
    pub speed: f32,
    pub keep_pitch: bool,
    pub transpose_semitones: i32,
    pub reverb_amount: f32,
    pub reverb_room: ReverbRoom,

    // Music Videos
    pub songs_not_videos: bool,
    pub show_music_videos: bool,
    pub video_quality: String,
    pub ambient_light: bool,
    pub animated_covers: bool,
    pub hide_videos_in_search: bool,
    pub skip_non_music_parts: bool,

    // Lyrics
    pub show_romans: bool,
    pub show_trans: bool,
    pub translate_into: String,
    pub lyric_look: Option<String>,
    pub lyric_scale: f32,
    pub lyric_weight: Option<String>,
    pub translation_scale: f32,
    pub quick_lyric_scroll: bool,
    pub lyrics_full_fps: bool,
    pub lyric_offset_ms: i32,
    pub lyric_trim_word_ms: i32,
    pub lyric_trim_line_ms: i32,
    pub lyric_providers: Vec<String>,

    // Appearance
    pub mode: AppearanceMode,
    pub theme_id: String,
    pub accent_source: String,
    pub custom_accent: [u8; 3],
    pub accent_controls: bool,
    pub always_show_seek_knob: bool,
    pub centered_search_bar: bool,
    pub anim_bg: bool,
    pub bg_speed: f32,
    pub bg_brightness: f32,
    pub anim_speed: f32,
    pub smooth_scroll: bool,
    pub rubber_band: bool,
    pub flat_bg: bool,
    pub flat_color: [u8; 3],
    pub frosted_glass: bool,
    pub reactive_bg: bool,
    pub visualizer: bool,
    pub dim_bright: bool,
    pub font_name: Option<String>,
    pub ui_zoom: f32,
    pub time_left: bool,
    pub sidebar_collapsed: bool,
    pub queue_width: f32,
    pub app_icon: String,

    // Downloads
    pub download_dir: Option<String>,
    pub download_liked: bool,
    pub kept_cleanup: bool,
    pub download_folder_per_list: bool,
    pub download_lyrics: FileLyricsMode,
    pub download_format: DownloadFormat,
    pub download_opus_fallback_aac: bool,

    // Network & Integrations
    pub backup_stream: bool,
    pub local_network_speakers: bool,
    pub proxy_mode: ProxyMode,
    pub proxy_address: String,
    pub remote_enabled: bool,
    pub media_controls: bool,
    pub song_notifications: bool,
    pub open_on: String,
    pub youtube_links_on_share: bool,

    // Scrobbling & Desktop-gated
    pub lastfm_username: Option<String>,
    pub listenbrainz_username: Option<String>,
    pub listenbrainz_server: String,
    pub discord_enabled: bool,
    pub close_to_tray: bool,
    pub auto_mini_on_focus_loss: bool,
    pub auto_update: bool,
    pub update_channel: String,

    // Per-song & per-list state
    pub list_sorts: HashMap<String, String>,
    pub resume_points: HashMap<String, u64>,
    pub kept_downloaded: Vec<String>,
    pub last_version: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: None,
            content_language: "en".to_string(),
            content_country: "US".to_string(),
            hide_explicit: false,
            show_podcasts: true,
            show_comments: true,
            restricted_mode: false,
            hidden_home_sections: Vec::new(),

            ratings_player_button: true,
            ratings_list_icons: true,
            ratings_dim_disliked: true,
            ratings_skip_disliked: false,
            ratings_dislike_notices: true,
            ratings_unlike_notices: true,
            ratings_safe_likes: false,

            autoplay: true,
            pick_up_queue: false,
            resume_on_open: true,
            shuffle_unplayed_albums: false,
            smart_shuffle: false,
            gapless: true,
            crossfade: false,
            crossfade_secs: 4.0,
            crossfade_style: CrossfadeStyle::Smooth,
            crossfade_on_skip: false,
            skip_silence: false,
            keep_screen_on: false,

            volume: 1.0,
            muted: false,
            normalization: NormalizationMode::Normal,
            logarithmic_volume: true,
            volume_step: 0.05,
            fade_on_pause: true,
            high_quality_audio: true,
            output_device_name: None,
            headphone_crossfeed: CrossfeedStrength::Off,
            mono_audio: false,
            balance: 0.0,
            eq_enabled: false,
            eq_preset: EqPreset::Flat,
            eq_bands_db: [0.0; 10],
            eq_prevent_clipping: true,

            speed: 1.0,
            keep_pitch: true,
            transpose_semitones: 0,
            reverb_amount: 0.0,
            reverb_room: ReverbRoom::Room,

            songs_not_videos: false,
            show_music_videos: true,
            video_quality: "720p".to_string(),
            ambient_light: true,
            animated_covers: true,
            hide_videos_in_search: false,
            skip_non_music_parts: true,

            show_romans: false,
            show_trans: false,
            translate_into: "en".to_string(),
            lyric_look: None,
            lyric_scale: 1.0,
            lyric_weight: None,
            translation_scale: 0.85,
            quick_lyric_scroll: false,
            lyrics_full_fps: true,
            lyric_offset_ms: 0,
            lyric_trim_word_ms: 0,
            lyric_trim_line_ms: 0,
            lyric_providers: vec![
                "BLyrics".to_string(),
                "Unison".to_string(),
                "BiniLyrics".to_string(),
                "LRCLIB".to_string(),
                "NetEase".to_string(),
                "QQ".to_string(),
                "KuGou".to_string(),
                "YouTube".to_string(),
            ],

            mode: AppearanceMode::System,
            theme_id: "ytm-rs".to_string(),
            accent_source: "theme".to_string(),
            custom_accent: [255, 68, 88],
            accent_controls: true,
            always_show_seek_knob: false,
            centered_search_bar: false,
            anim_bg: true,
            bg_speed: 1.0,
            bg_brightness: 1.0,
            anim_speed: 1.0,
            smooth_scroll: true,
            rubber_band: true,
            flat_bg: false,
            flat_color: [12, 10, 14],
            frosted_glass: true,
            reactive_bg: false,
            visualizer: false,
            dim_bright: true,
            font_name: None,
            ui_zoom: 1.0,
            time_left: false,
            sidebar_collapsed: false,
            queue_width: 340.0,
            app_icon: "classic".to_string(),

            download_dir: None,
            download_liked: false,
            kept_cleanup: false,
            download_folder_per_list: true,
            download_lyrics: FileLyricsMode::Timed,
            download_format: DownloadFormat::Aac,
            download_opus_fallback_aac: true,

            backup_stream: false,
            local_network_speakers: true,
            proxy_mode: ProxyMode::System,
            proxy_address: String::new(),
            remote_enabled: false,
            media_controls: true,
            song_notifications: true,
            open_on: "home".to_string(),
            youtube_links_on_share: false,

            lastfm_username: None,
            listenbrainz_username: None,
            listenbrainz_server: String::new(),
            discord_enabled: false,
            close_to_tray: false,
            auto_mini_on_focus_loss: false,
            auto_update: true,
            update_channel: "stable".to_string(),

            list_sorts: HashMap::new(),
            resume_points: HashMap::new(),
            kept_downloaded: Vec::new(),
            last_version: APP_VERSION.to_string(),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportedSettingsEnvelope {
    pub format: String,
    pub version: String,
    pub settings: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsImportError {
    Unreadable(String),
    NotASettingsFile,
    FromNewerApp(String),
    Empty,
    BadValue { setting: String },
}

impl Settings {
    pub fn load_or_default(path: &Path) -> Self {
        let Ok(raw) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let mut s: Self = serde_json::from_str(&raw).unwrap_or_default();
        // Per settings-playback-speed: "Back to normal each time ytm-rs starts."
        s.speed = 1.0;
        s.transpose_semitones = 0;
        s.reverb_amount = 0.0;
        s
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(path, json)
    }

    pub fn apply_theme_defaults(&mut self) {
        let theme = crate::theme::find_theme(&self.theme_id);
        if self.font_name.is_none()
            && let Some(ref font) = theme.app.font
            && !font.is_empty()
        {
            self.font_name = Some(font.clone());
        }
        if let Some(bg) = theme.background.speed
            && self.bg_speed <= 0.0
        {
            self.bg_speed = bg;
        }
    }

    pub fn export_json(&self) -> serde_json::Result<String> {
        let mut cloned = self.clone();
        // Exclude machine-local paths/devices per settings-settings-file-desc
        cloned.output_device_name = None;
        cloned.download_dir = None;
        cloned.lastfm_username = None;
        cloned.listenbrainz_username = None;
        let val = serde_json::to_value(cloned)?;
        let env = ExportedSettingsEnvelope {
            format: SETTINGS_FILE_MAGIC.to_string(),
            version: APP_VERSION.to_string(),
            settings: val,
        };
        serde_json::to_string_pretty(&env)
    }

    pub fn import_json(raw: &str) -> Result<Self, SettingsImportError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(SettingsImportError::Empty);
        }
        let env: ExportedSettingsEnvelope =
            serde_json::from_str(trimmed).map_err(|_| SettingsImportError::NotASettingsFile)?;
        if env.format != SETTINGS_FILE_MAGIC {
            return Err(SettingsImportError::NotASettingsFile);
        }
        if compare_semver(&env.version, APP_VERSION) == std::cmp::Ordering::Greater {
            return Err(SettingsImportError::FromNewerApp(env.version));
        }
        let obj = env
            .settings
            .as_object()
            .ok_or(SettingsImportError::NotASettingsFile)?;
        if obj.is_empty() {
            return Err(SettingsImportError::Empty);
        }
        let mut merged = serde_json::to_value(Settings::default())
            .map_err(|_| SettingsImportError::NotASettingsFile)?;
        let target = merged
            .as_object_mut()
            .ok_or(SettingsImportError::NotASettingsFile)?;
        for (k, v) in obj {
            target.insert(k.clone(), v.clone());
        }
        let mut out: Settings = serde_json::from_value(merged).map_err(|e| {
            SettingsImportError::BadValue {
                setting: e.to_string(),
            }
        })?;
        // Validate clamped bounds
        if !(0.25..=3.0).contains(&out.speed) {
            return Err(SettingsImportError::BadValue {
                setting: "speed".to_string(),
            });
        }
        if !(-12..=12).contains(&out.transpose_semitones) {
            return Err(SettingsImportError::BadValue {
                setting: "transpose_semitones".to_string(),
            });
        }
        out.speed = out.speed.clamp(0.25, 3.0);
        out.volume = out.volume.clamp(0.0, 1.0);
        out.balance = out.balance.clamp(-1.0, 1.0);
        Ok(out)
    }
}

fn compare_semver(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| -> (u32, u32, u32) {
        let mut it = s.trim().trim_start_matches('v').split('.');
        let x = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        let y = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        let z = it
            .next()
            .and_then(|v| v.split('-').next())
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        (x, y, z)
    };
    parse(a).cmp(&parse(b))
}
