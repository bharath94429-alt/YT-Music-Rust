use std::path::PathBuf;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EdgeInsets {
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
    pub ime_bottom: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginKind {
    YouTubeMusic,
    Spotify,
    LastFm,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MediaAction {
    Play,
    Pause,
    Toggle,
    Next,
    Prev,
    SeekToMs(u64),
    Stop,
    SetVolume(f32),
    DeepLink(String),
}

#[derive(Debug, Clone, Default)]
pub struct MediaMetadataSnapshot {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub video_id: String,
    pub duration_ms: u64,
    pub position_ms: u64,
    pub playing: bool,
    pub artwork_bytes: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoftInputEvent {
    pub text: Option<String>,
    pub selection_start: usize,
    pub selection_end: usize,
    pub submit: bool,
    pub dismissed: bool,
}

/// Platform abstraction decoupling desktop OS integrations from Android JNI / Foreground Service / Keystore / WebView.
pub trait PlatformBridge: Send + Sync {
    fn is_android(&self) -> bool {
        false
    }

    fn data_dir(&self) -> PathBuf;
    fn cache_dir(&self) -> PathBuf;
    fn download_dir(&self) -> PathBuf;

    fn read_secret(&self, key: &str) -> Option<String>;
    fn write_secret(&self, key: &str, value: &str) -> anyhow::Result<()>;
    fn delete_secret(&self, key: &str) -> anyhow::Result<()>;

    fn open_login_webview(&self, kind: LoginKind, auth_url: Option<&str>);
    fn poll_login_cookie(&self) -> Option<(LoginKind, String)>;

    fn update_media_session(&self, meta: &MediaMetadataSnapshot);
    fn poll_media_actions(&self) -> Vec<MediaAction>;

    fn system_insets(&self) -> EdgeInsets {
        EdgeInsets::default()
    }

    fn set_soft_keyboard(&self, _visible: bool) {}
    fn sync_soft_input_text(&self, _text: &str, _ime_search: bool) {}
    fn poll_soft_input(&self) -> Option<SoftInputEvent> {
        None
    }
    fn set_keep_screen_on(&self, _keep_on: bool) {}
    fn set_app_icon_style(&self, _style_id: &str) {}
    fn haptic_feedback(&self) {}

    fn start_recognition_capture(&self) -> anyhow::Result<()> {
        Ok(())
    }
    fn poll_recognition_pcm_16khz(&self) -> Option<Vec<f32>> {
        None
    }
    fn stop_recognition_capture(&self) {}

    fn poll_back_pressed(&self) -> bool {
        false
    }
    fn share_url(&self, _title: &str, _url: &str) {}
}

pub struct DesktopBridge {
    base_data: PathBuf,
    base_cache: PathBuf,
    base_downloads: PathBuf,
}

impl Default for DesktopBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl DesktopBridge {
    pub fn new() -> Self {
        let home = std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("."));
        #[cfg(target_os = "macos")]
        let data = home.join("Library/Application Support/ytm-rs");
        #[cfg(not(target_os = "macos"))]
        let data = home.join(".local/share/ytm-rs");

        #[cfg(target_os = "macos")]
        let cache = home.join("Library/Caches/ytm-rs");
        #[cfg(not(target_os = "macos"))]
        let cache = home.join(".cache/ytm-rs");

        let downloads = home.join("Music/ytm-rs");
        Self {
            base_data: data,
            base_cache: cache,
            base_downloads: downloads,
        }
    }

    fn secret_file(&self) -> PathBuf {
        self.base_data.join("vault.bin")
    }
}

impl PlatformBridge for DesktopBridge {
    fn data_dir(&self) -> PathBuf {
        self.base_data.clone()
    }

    fn cache_dir(&self) -> PathBuf {
        self.base_cache.clone()
    }

    fn download_dir(&self) -> PathBuf {
        self.base_downloads.clone()
    }

    fn read_secret(&self, key: &str) -> Option<String> {
        use ytm_core::vault::CredentialVault;
        ytm_core::vault::FileVault::new(self.secret_file())
            .get_secret(key)
            .ok()
            .flatten()
    }

    fn write_secret(&self, key: &str, value: &str) -> anyhow::Result<()> {
        use ytm_core::vault::CredentialVault;
        ytm_core::vault::FileVault::new(self.secret_file()).set_secret(key, value)
    }

    fn delete_secret(&self, key: &str) -> anyhow::Result<()> {
        use ytm_core::vault::CredentialVault;
        ytm_core::vault::FileVault::new(self.secret_file()).delete_secret(key)
    }

    fn open_login_webview(&self, _kind: LoginKind, _auth_url: Option<&str>) {
        #[cfg(not(target_os = "android"))]
        if let Some(url) = _auth_url {
            #[cfg(target_os = "macos")]
            let _ = std::process::Command::new("open").arg(url).spawn();
            #[cfg(target_os = "linux")]
            let _ = std::process::Command::new("xdg-open").arg(url).spawn();
            #[cfg(not(any(target_os = "macos", target_os = "linux")))]
            let _ = url;
        }
    }

    fn poll_login_cookie(&self) -> Option<(LoginKind, String)> {
        None
    }

    fn update_media_session(&self, _meta: &MediaMetadataSnapshot) {}

    fn poll_media_actions(&self) -> Vec<MediaAction> {
        Vec::new()
    }
}
