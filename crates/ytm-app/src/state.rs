use crate::bridge::{LoginKind, MediaAction, MediaMetadataSnapshot, PlatformBridge};
use crate::shader::SharedBackdropTexture;
use egui::{ColorImage, TextureHandle, TextureOptions};
use parking_lot::Mutex;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::sync::mpsc;
use ytm_core::audio::AudioEngine;
use ytm_core::backdrop::{BackdropAnimator, extract_palette_from_rgb};
use ytm_core::innertube::{AuthCookies, InnertubeClient, parse_media_link};
use ytm_core::jam::{JAM_WS_URL, JamClientMsg, JamHandle, JamServerEvent, apply_jam_event, connect_jam};
use ytm_core::lastfm::{LastFmCredentials, build_lastfm_auth_url, get_session, get_token, scrobble_plays, update_now_playing};
use ytm_core::lyrics::{LyricsResult, fetch_lyrics, translate_lines};
use ytm_core::model::{
    AccountState, ArtistPage, CollectionPage, DownloadItem, HomePage, JamOrder, JamState,
    LikeStatus, OfflinePlaylist, RecognizedSong, SearchResults, SongComment, SponsorSegment, Track,
};
use ytm_core::recognize::{SHAZAM_SAMPLE_RATE, compute_24_band_meter, identify_with_shazam};
use ytm_core::remote::{DEFAULT_REMOTE_PORT, RemoteAction, RemoteSnapshot, start_remote_server};
use ytm_core::scrobble::{QueuedPlay, listenbrainz_submit, listenbrainz_validate_token, load_queue, save_queue};
use ytm_core::settings::Settings;
use ytm_core::sponsorblock::{active_skip_target, fetch_skip_segments};
use ytm_core::stream::{download_audio_bytes, resolve_local_track_bytes, save_cached_audio};
use ytm_core::theme::{Theme, ThemeConfColors, find_theme, parse_theme_conf};
use ytm_core::transfer::{SpotifyPlaylistInfo, TransferTrackMatch, parse_spotify_playlist_url};
use ytm_core::ytm::{PlaybackQueue, now_unix_secs, should_scrobble};
use ytm_core::downloads::{load_downloads, load_offline_playlists, save_downloads, tag_downloaded_file, target_download_path};
use ytm_core::cast::{NetworkSpeaker, discover_speakers};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Route {
    Home,
    Explore,
    Search,
    Library,
    Downloads,
    Collection(String),
    Artist(String),
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum NowPlayingTab {
    #[default]
    UpNext,
    Lyrics,
    Related,
    Comments,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchFilterTab {
    #[default]
    All,
    Songs,
    Videos,
    Albums,
    Artists,
    Playlists,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActiveTextField {
    Search,
    SettingsFilter,
    CommandPalette,
    JamName,
    JamCode,
    SpotifyUrl,
    CookieHeader,
    ListenBrainzToken,
    LastFmKey,
    LastFmSecret,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActiveSheet {
    None,
    Equalizer,
    SpeedEffects,
    Recognize,
    Jam,
    Transfer,
    LoginCookie,
    Account,
    Speakers,
    CommandPalette,
    TrackActions,
}

#[derive(Debug, Clone)]
pub struct ToastBanner {
    pub text: String,
    pub is_error: bool,
    pub expires_at: f64,
}

pub enum AsyncEvent {
    HomeLoaded(Result<HomePage, String>),
    ExploreLoaded(Result<HomePage, String>),
    SearchLoaded(Result<SearchResults, String>),
    CollectionLoaded(Result<CollectionPage, String>),
    ArtistLoaded(Result<ArtistPage, String>),
    AccountLoaded(Result<AccountState, String>),
    LyricsLoaded {
        video_id: String,
        result: Option<LyricsResult>,
    },
    LyricsTranslated {
        video_id: String,
        translated: Vec<String>,
    },
    CommentsLoaded {
        video_id: String,
        comments: Vec<SongComment>,
    },
    RelatedLoaded {
        video_id: String,
        tracks: Vec<Track>,
    },
    SponsorSegmentsLoaded {
        video_id: String,
        segments: Vec<SponsorSegment>,
    },
    AudioDecoded {
        generation: u64,
        track: Track,
        pcm_stereo: Vec<f32>,
        sample_rate: u32,
        duration_ms: u64,
        loudness_db: Option<f32>,
    },
    AudioFailed {
        generation: u64,
        error: String,
    },
    ImageLoaded {
        url: String,
        w: u32,
        h: u32,
        rgba: Vec<u8>,
    },
    Recognized(Result<Option<RecognizedSong>, String>),
    DownloadDone {
        track: Track,
        item: DownloadItem,
    },
    DownloadFailed(String),
    SpeakersFound(Vec<NetworkSpeaker>),
    Toast {
        text: String,
        is_error: bool,
    },
    ListenBrainzConnected(Result<String, String>),
    LastFmTokenReady {
        token: String,
        url: String,
    },
    LastFmSessionReady(Result<(String, String), String>),
    SpotifyTransferPreview(Result<SpotifyPlaylistInfo, String>),
    SpotifyMatchesReady(Vec<TransferTrackMatch>),
    RemoteCmd(RemoteAction),
    JamEvent(JamServerEvent),
}

pub struct SharedNetworkContext {
    pub innertube: tokio::sync::Mutex<InnertubeClient>,
    pub http: reqwest::Client,
}

#[derive(Clone)]
pub struct UiEventSender {
    tx: mpsc::UnboundedSender<AsyncEvent>,
    ctx: Arc<Mutex<Option<egui::Context>>>,
}

impl UiEventSender {
    pub fn send(&self, ev: AsyncEvent) -> Result<(), mpsc::error::SendError<AsyncEvent>> {
        let res = self.tx.send(ev);
        if let Some(c) = self.ctx.lock().as_ref() {
            c.request_repaint();
        }
        res
    }

    pub fn set_ctx(&self, ctx: &egui::Context) {
        let mut slot = self.ctx.lock();
        if slot.is_none() {
            *slot = Some(ctx.clone());
        }
    }
}

pub struct AppController {
    pub bridge: Arc<dyn PlatformBridge>,
    pub rt: tokio::runtime::Runtime,
    pub net: Arc<SharedNetworkContext>,
    pub audio: AudioEngine,
    pub queue: PlaybackQueue,
    pub settings: Settings,
    pub i18n: ytm_core::i18n::I18n,
    pub theme_conf: Option<ThemeConfColors>,

    pub ev_tx: UiEventSender,
    pub ev_rx: mpsc::UnboundedReceiver<AsyncEvent>,

    // Navigation & UI flags
    pub route: Route,
    pub nav_history: Vec<Route>,
    pub now_playing_open: bool,
    pub now_playing_tab: NowPlayingTab,
    pub np_show_tab: bool,
    pub active_sheet: ActiveSheet,
    pub video_mode: bool,

    // Search & inputs
    pub search_input: String,
    pub settings_filter: String,
    pub command_query: String,
    pub cookie_input: String,
    pub jam_name_input: String,
    pub jam_code_input: String,
    pub lb_token_input: String,
    pub lfm_api_key_input: String,
    pub lfm_api_secret_input: String,
    pub pending_lfm_token: Option<String>,
    pub spotify_url_input: String,
    pub spotify_cookie_input: String,
    pub focused_field: Option<ActiveTextField>,
    pub focused_field_id: Option<egui::Id>,
    pub search_filter_tab: SearchFilterTab,
    pub recent_searches: Vec<String>,
    pub context_track: Option<(Track, Vec<Track>, usize)>,
    pub page_scroll_y: f32,
    pub np_art_scale: f32,
    pub sheet_anim: f32,

    // Page data
    pub home: Option<HomePage>,
    pub home_loading: bool,
    pub explore: Option<HomePage>,
    pub explore_loading: bool,
    pub search_results: Option<SearchResults>,
    pub search_loading: bool,
    pub collections: HashMap<String, CollectionPage>,
    pub artists: HashMap<String, ArtistPage>,
    pub account: AccountState,
    pub lyrics_by_vid: HashMap<String, LyricsResult>,
    pub comments_by_vid: HashMap<String, Vec<SongComment>>,
    pub related_by_vid: HashMap<String, Vec<Track>>,
    pub sponsor_by_vid: HashMap<String, Vec<SponsorSegment>>,

    // Downloads & offline playlists
    pub downloads: Vec<DownloadItem>,
    pub offline_playlists: Vec<OfflinePlaylist>,

    // Playback state
    pub play_gen: u64,
    pub current_track_started_ms: u64,
    pub scrobbled_current: bool,
    pub scrub_dragging_ms: Option<u64>,
    pub last_media_sync: f64,
    pub last_settings_save: f64,
    pub settings_dirty: bool,
    pub seek_requested_ms: Option<u64>,
    pub active_pcm_buf: Option<(Vec<f32>, u32)>,

    // Shader & textures
    pub backdrop: BackdropAnimator,
    pub tex_swap: Arc<SharedBackdropTexture>,
    pub last_cover_url: Option<String>,
    pub images_loading: HashSet<String>,
    pub textures: HashMap<String, TextureHandle>,
    pub raw_images: HashMap<String, (u32, u32, Vec<u8>)>,

    // Integrations state
    pub recognizing: bool,
    pub recognition_samples: Vec<f32>,
    pub recognition_bars: [f32; 24],
    pub recognized_song: Option<RecognizedSong>,
    pub recognition_error: Option<String>,
    pub jam_state: JamState,
    pub jam_handle: Option<JamHandle>,
    pub speakers: Vec<NetworkSpeaker>,
    pub spotify_preview: Option<SpotifyPlaylistInfo>,
    pub spotify_matches: Vec<TransferTrackMatch>,
    pub remote_port: Option<u16>,
    pub toasts: Vec<ToastBanner>,

    // Cached icon textures for Settings picker
    pub style_icon_textures: HashMap<String, TextureHandle>,
    pub applied_font_name: Option<String>,
}

impl AppController {
    pub fn new(bridge: Arc<dyn PlatformBridge>, cc_time: f64) -> Self {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("create tokio runtime");
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(25))
            .build()
            .unwrap_or_default();

        let data_dir = bridge.data_dir();
        let settings_path = data_dir.join("settings.json");
        let mut settings = Settings::load_or_default(&settings_path);
        settings.apply_theme_defaults();

        let cookie_secret = bridge.read_secret("ytm_cookie");
        let mut innertube = InnertubeClient::new(http.clone());
        innertube.hl = settings.content_language.clone();
        innertube.gl = settings.content_country.clone();
        innertube.restricted_mode = settings.restricted_mode;
        if let Some(ref c) = cookie_secret
            && let Ok(auth) = AuthCookies::from_cookie_header(c)
        {
            innertube.auth = Some(auth);
        }

        let audio = AudioEngine::new().unwrap_or_else(|e| {
            tracing::warn!("AudioEngine init fallback: {e}");
            AudioEngine::new_silent()
        });
        let downloads = load_downloads(&data_dir.join("downloads.json"));
        let offline_playlists = load_offline_playlists(&data_dir.join("offline_playlists.json"));

        let (raw_tx, ev_rx) = mpsc::unbounded_channel();
        let ev_tx = UiEventSender {
            tx: raw_tx,
            ctx: Arc::new(Mutex::new(None)),
        };
        let net = Arc::new(SharedNetworkContext {
            innertube: tokio::sync::Mutex::new(innertube),
            http,
        });

        let i18n = ytm_core::i18n::I18n::new(settings.language.as_deref());
        let theme_conf = std::fs::read_to_string(data_dir.join("theme.conf"))
            .ok()
            .map(|raw| parse_theme_conf(&raw));

        let mut ctrl = Self {
            bridge,
            rt,
            net,
            audio,
            queue: PlaybackQueue {
                smart_shuffle: settings.smart_shuffle,
                ..Default::default()
            },
            settings,
            i18n,
            theme_conf,
            ev_tx,
            ev_rx,
            route: Route::Home,
            nav_history: Vec::new(),
            now_playing_open: false,
            now_playing_tab: NowPlayingTab::UpNext,
            np_show_tab: false,
            active_sheet: ActiveSheet::None,
            video_mode: false,
            search_input: String::new(),
            settings_filter: String::new(),
            command_query: String::new(),
            cookie_input: String::new(),
            jam_name_input: "Listener".to_string(),
            jam_code_input: String::new(),
            lb_token_input: String::new(),
            lfm_api_key_input: String::new(),
            lfm_api_secret_input: String::new(),
            pending_lfm_token: None,
            spotify_url_input: String::new(),
            spotify_cookie_input: String::new(),
            focused_field: None,
            focused_field_id: None,
            search_filter_tab: SearchFilterTab::All,
            recent_searches: Vec::new(),
            context_track: None,
            page_scroll_y: 0.0,
            np_art_scale: 0.92,
            sheet_anim: 0.0,
            home: None,
            home_loading: true,
            explore: None,
            explore_loading: false,
            search_results: None,
            search_loading: false,
            collections: HashMap::new(),
            artists: HashMap::new(),
            account: AccountState::default(),
            lyrics_by_vid: HashMap::new(),
            comments_by_vid: HashMap::new(),
            related_by_vid: HashMap::new(),
            sponsor_by_vid: HashMap::new(),
            downloads,
            offline_playlists,
            play_gen: 0,
            current_track_started_ms: 0,
            scrobbled_current: false,
            scrub_dragging_ms: None,
            last_media_sync: cc_time,
            last_settings_save: cc_time,
            settings_dirty: false,
            seek_requested_ms: None,
            active_pcm_buf: None,
            backdrop: BackdropAnimator::default(),
            tex_swap: Arc::new(SharedBackdropTexture {
                inner: Mutex::new(Default::default()),
            }),
            last_cover_url: None,
            images_loading: HashSet::new(),
            textures: HashMap::new(),
            raw_images: HashMap::new(),
            recognizing: false,
            recognition_samples: Vec::new(),
            recognition_bars: [0.0; 24],
            recognized_song: None,
            recognition_error: None,
            jam_state: JamState::default(),
            jam_handle: None,
            speakers: Vec::new(),
            spotify_preview: None,
            spotify_matches: Vec::new(),
            remote_port: None,
            toasts: Vec::new(),
            style_icon_textures: HashMap::new(),
            applied_font_name: None,
        };

        ctrl.sync_audio_dsp(None);
        ctrl.refresh_home(None);
        if ctrl.bridge.read_secret("ytm_cookie").is_some() {
            ctrl.refresh_account();
        }
        if ctrl.settings.remote_enabled {
            ctrl.maybe_start_remote();
        }
        ctrl
    }

    pub fn active_theme(&self) -> &'static Theme {
        find_theme(&self.settings.theme_id)
    }

    pub fn push_toast(&mut self, text: impl Into<String>, is_error: bool, now: f64) {
        self.toasts.push(ToastBanner {
            text: text.into(),
            is_error,
            expires_at: now + if is_error { 5.0 } else { 3.2 },
        });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub fn navigate(&mut self, r: Route) {
        if self.route != r {
            self.nav_history.push(self.route.clone());
            self.route = r.clone();
            self.page_scroll_y = 0.0;
            self.focused_field = None;
            self.bridge.set_soft_keyboard(false);
            match &r {
                Route::Explore if self.explore.is_none() => self.refresh_explore(),
                Route::Collection(id) if !self.collections.contains_key(id) => self.load_collection(id.clone()),
                Route::Artist(id) if !self.artists.contains_key(id) => self.load_artist(id.clone()),
                _ => {}
            }
        }
        self.now_playing_open = false;
    }

    pub fn open_track_actions(&mut self, track: Track, list: Vec<Track>, idx: usize) {
        self.bridge.haptic_feedback();
        self.context_track = Some((track, list, idx));
        self.active_sheet = ActiveSheet::TrackActions;
    }

    pub fn route_title(&self) -> String {
        match &self.route {
            Route::Home => self.i18n.t("settings-home"),
            Route::Explore => self.i18n.t("nav-explore"),
            Route::Search => self.i18n.t("settings-search"),
            Route::Library => self.i18n.t("nav-library"),
            Route::Downloads => self.i18n.t("settings-downloads"),
            Route::Collection(bid) => self
                .collections
                .get(bid)
                .map(|c| c.title.clone())
                .unwrap_or_else(|| "Playlist".to_string()),
            Route::Artist(bid) => self
                .artists
                .get(bid)
                .map(|a| a.name.clone())
                .unwrap_or_else(|| "Artist".to_string()),
            Route::Settings => self.i18n.t("settings-title"),
        }
    }

    pub fn field_text(&self, field: ActiveTextField) -> &str {
        match field {
            ActiveTextField::Search => &self.search_input,
            ActiveTextField::SettingsFilter => &self.settings_filter,
            ActiveTextField::CommandPalette => &self.command_query,
            ActiveTextField::JamName => &self.jam_name_input,
            ActiveTextField::JamCode => &self.jam_code_input,
            ActiveTextField::SpotifyUrl => &self.spotify_url_input,
            ActiveTextField::CookieHeader => &self.cookie_input,
            ActiveTextField::ListenBrainzToken => &self.lb_token_input,
            ActiveTextField::LastFmKey => &self.lfm_api_key_input,
            ActiveTextField::LastFmSecret => &self.lfm_api_secret_input,
        }
    }

    pub fn field_text_mut(&mut self, field: ActiveTextField) -> &mut String {
        match field {
            ActiveTextField::Search => &mut self.search_input,
            ActiveTextField::SettingsFilter => &mut self.settings_filter,
            ActiveTextField::CommandPalette => &mut self.command_query,
            ActiveTextField::JamName => &mut self.jam_name_input,
            ActiveTextField::JamCode => &mut self.jam_code_input,
            ActiveTextField::SpotifyUrl => &mut self.spotify_url_input,
            ActiveTextField::CookieHeader => &mut self.cookie_input,
            ActiveTextField::ListenBrainzToken => &mut self.lb_token_input,
            ActiveTextField::LastFmKey => &mut self.lfm_api_key_input,
            ActiveTextField::LastFmSecret => &mut self.lfm_api_secret_input,
        }
    }

    pub fn focus_soft_field(&mut self, field: ActiveTextField, egui_id: egui::Id) {
        let changed_target = self.focused_field != Some(field);
        self.focused_field = Some(field);
        self.focused_field_id = Some(egui_id);
        let cur = self.field_text(field).to_string();
        if changed_target {
            self.bridge
                .sync_soft_input_text(&cur, field == ActiveTextField::Search);
        }
        self.bridge.set_soft_keyboard(true);
    }

    pub fn clear_soft_field(&mut self, field: ActiveTextField, ctx: &egui::Context) {
        self.field_text_mut(field).clear();
        if self.focused_field == Some(field) {
            self.bridge
                .sync_soft_input_text("", field == ActiveTextField::Search);
            if let Some(id) = self.focused_field_id
                && let Some(mut state) = egui::TextEdit::load_state(ctx, id)
            {
                state.cursor.set_char_range(Some(egui::text::CCursorRange::one(
                    egui::text::CCursor::new(0),
                )));
                state.store(ctx, id);
            }
        }
    }

    pub fn handle_back(&mut self) -> bool {
        if self.focused_field.take().is_some() {
            self.bridge.set_soft_keyboard(false);
        }
        if self.active_sheet != ActiveSheet::None {
            self.active_sheet = ActiveSheet::None;
            return true;
        }
        if self.now_playing_open {
            if self.np_show_tab {
                self.np_show_tab = false;
            } else {
                self.now_playing_open = false;
            }
            return true;
        }
        if let Some(prev) = self.nav_history.pop() {
            self.route = prev;
            self.page_scroll_y = 0.0;
            return true;
        }
        false
    }

    pub fn mark_settings_dirty(&mut self) {
        self.settings_dirty = true;
    }

    pub fn sync_audio_dsp(&self, track_loudness_db: Option<f32>) {
        let mut cfg = self.audio.state.dsp.lock();
        cfg.volume = self.settings.volume;
        cfg.muted = self.settings.muted;
        cfg.logarithmic_volume = self.settings.logarithmic_volume;
        cfg.normalization = self.settings.normalization;
        if let Some(ldb) = track_loudness_db {
            cfg.track_loudness_db = Some(ldb);
        }
        cfg.mono = self.settings.mono_audio;
        cfg.balance = self.settings.balance;
        cfg.crossfeed = self.settings.headphone_crossfeed;
        cfg.eq_enabled = self.settings.eq_enabled;
        cfg.eq_bands_db = self.settings.eq_bands_db;
        cfg.eq_prevent_clipping = self.settings.eq_prevent_clipping;
        cfg.reverb_amount = self.settings.reverb_amount;
        cfg.reverb_room = self.settings.reverb_room;
        cfg.speed = self.settings.speed;
    }

    pub fn maybe_start_remote(&mut self) {
        if self.remote_port.is_some() {
            return;
        }
        let snap = Arc::new(Mutex::new(RemoteSnapshot::default()));
        // Convert to parking_lot::RwLock wrapper
        let rw = Arc::new(parking_lot::RwLock::new(RemoteSnapshot::default()));
        let (rtx, mut rrx) = mpsc::unbounded_channel();
        let ev_tx = self.ev_tx.clone();
        self.rt.spawn(async move {
            let _ = snap;
            if let Ok(port) = start_remote_server(DEFAULT_REMOTE_PORT, rw, rtx).await {
                let _ = ev_tx.send(AsyncEvent::Toast {
                    text: format!("Remote server listening on 127.0.0.1:{port}"),
                    is_error: false,
                });
            }
            while let Some(act) = rrx.recv().await {
                let _ = ev_tx.send(AsyncEvent::RemoteCmd(act));
            }
        });
        self.remote_port = Some(DEFAULT_REMOTE_PORT);
    }

    pub fn refresh_home(&mut self, chip_params: Option<String>) {
        self.home_loading = true;
        let net = Arc::clone(&self.net);
        let tx = self.ev_tx.clone();
        self.rt.spawn(async move {
            let mut client = net.innertube.lock().await;
            let _ = client.ensure_visitor_data().await;
            let res = client.home(chip_params.as_deref()).await.map_err(|e| e.to_string());
            let _ = tx.send(AsyncEvent::HomeLoaded(res));
        });
    }

    pub fn refresh_explore(&mut self) {
        self.explore_loading = true;
        let net = Arc::clone(&self.net);
        let tx = self.ev_tx.clone();
        self.rt.spawn(async move {
            let mut client = net.innertube.lock().await;
            let _ = client.ensure_visitor_data().await;
            let res = client.explore().await.map_err(|e| e.to_string());
            let _ = tx.send(AsyncEvent::ExploreLoaded(res));
        });
    }

    pub fn run_search(&mut self, query: String) {
        let trimmed = query.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        self.recent_searches.retain(|s| s != &trimmed);
        self.recent_searches.insert(0, trimmed.clone());
        self.recent_searches.truncate(8);
        if let Some(link) = parse_media_link(&trimmed) {
            match link {
                ytm_core::innertube::MediaLink::Video { video_id, playlist_id } => {
                    let t = Track {
                        video_id: video_id.clone(),
                        title: video_id,
                        playlist_id,
                        ..Default::default()
                    };
                    self.play_tracks(vec![t], 0);
                    return;
                }
                ytm_core::innertube::MediaLink::Playlist(pid) => {
                    self.navigate(Route::Collection(format!("VL{pid}")));
                    return;
                }
                ytm_core::innertube::MediaLink::Browse(bid) => {
                    self.navigate(Route::Collection(bid));
                    return;
                }
            }
        }
        self.search_loading = true;
        self.route = Route::Search;
        let net = Arc::clone(&self.net);
        let tx = self.ev_tx.clone();
        self.rt.spawn(async move {
            let mut client = net.innertube.lock().await;
            let _ = client.ensure_visitor_data().await;
            let res = client.search(&trimmed, None).await.map_err(|e| e.to_string());
            let _ = tx.send(AsyncEvent::SearchLoaded(res));
        });
    }

    pub fn load_collection(&mut self, browse_id: String) {
        let net = Arc::clone(&self.net);
        let tx = self.ev_tx.clone();
        self.rt.spawn(async move {
            let mut client = net.innertube.lock().await;
            let res = client.collection(&browse_id).await.map_err(|e| e.to_string());
            let _ = tx.send(AsyncEvent::CollectionLoaded(res));
        });
    }

    pub fn load_artist(&mut self, browse_id: String) {
        let net = Arc::clone(&self.net);
        let tx = self.ev_tx.clone();
        self.rt.spawn(async move {
            let mut client = net.innertube.lock().await;
            let res = client.artist(&browse_id).await.map_err(|e| e.to_string());
            let _ = tx.send(AsyncEvent::ArtistLoaded(res));
        });
    }

    pub fn refresh_account(&mut self) {
        let net = Arc::clone(&self.net);
        let tx = self.ev_tx.clone();
        self.rt.spawn(async move {
            let mut client = net.innertube.lock().await;
            let res = client.account_menu().await.map_err(|e| e.to_string());
            let _ = tx.send(AsyncEvent::AccountLoaded(res));
        });
    }

    pub fn apply_cookie_login(&mut self, raw_cookie: String, now: f64) {
        match AuthCookies::from_cookie_header(&raw_cookie) {
            Ok(auth) => {
                if let Err(e) = self.bridge.write_secret("ytm_cookie", &raw_cookie) {
                    self.push_toast(format!("Vault error: {e}"), true, now);
                    return;
                }
                let net = Arc::clone(&self.net);
                let tx = self.ev_tx.clone();
                self.rt.spawn(async move {
                    {
                        let mut c = net.innertube.lock().await;
                        c.auth = Some(auth);
                    }
                    let mut c = net.innertube.lock().await;
                    let res = c.account_menu().await.map_err(|e| e.to_string());
                    let _ = tx.send(AsyncEvent::AccountLoaded(res));
                });
                self.active_sheet = ActiveSheet::None;
                self.push_toast("Signed in to YouTube Music", false, now);
            }
            Err(e) => self.push_toast(e.to_string(), true, now),
        }
    }

    pub fn play_tracks(&mut self, tracks: Vec<Track>, start_idx: usize) {
        if tracks.is_empty() {
            return;
        }
        self.queue.set_queue(tracks, start_idx);
        if self.settings.smart_shuffle {
            self.queue.toggle_smart_shuffle();
        }
        self.start_current_track();
    }

    pub fn start_current_track(&mut self) {
        let Some(track) = self.queue.current().cloned() else {
            return;
        };
        self.play_gen = self.play_gen.wrapping_add(1);
        let generation = self.play_gen;
        self.current_track_started_ms = now_unix_secs();
        self.scrobbled_current = false;
        self.active_pcm_buf = None;
        self.audio.state.playing.store(false, std::sync::atomic::Ordering::Relaxed);
        self.audio.state.position_ms.store(0, std::sync::atomic::Ordering::Relaxed);
        self.audio
            .state
            .duration_ms
            .store(track.duration_ms.unwrap_or(0), std::sync::atomic::Ordering::Relaxed);

        let cache_dir = self.bridge.cache_dir();
        let net = Arc::clone(&self.net);
        let tx = self.ev_tx.clone();
        let high_q = self.settings.high_quality_audio;
        let songs_not_videos = self.settings.songs_not_videos;
        let backup = self.settings.backup_stream;
        let skip_sb = self.settings.skip_non_music_parts;

        // Spawn audio decode / network resolve task
        let tr_audio = track.clone();
        self.rt.spawn(async move {
            // Check local/cached first
            if let Some((bytes, ext)) = resolve_local_track_bytes(&tr_audio, Some(&cache_dir))
                && let Ok(decoded) = ytm_core::audio::decode_bytes_to_stereo_pcm(&bytes, ext)
            {
                let _ = tx.send(AsyncEvent::AudioDecoded {
                    generation,
                    track: tr_audio,
                    pcm_stereo: decoded.interleaved_stereo,
                    sample_rate: decoded.sample_rate,
                    duration_ms: decoded.duration_ms,
                    loudness_db: None,
                });
                return;
            }

            let resolved = {
                let mut client = net.innertube.lock().await;
                let _ = client.ensure_visitor_data().await;
                client
                    .resolve_audio_stream(&tr_audio.video_id, high_q, true, true)
                    .await
            };
            let _ = (songs_not_videos, backup);
            match resolved {
                Ok(mut sel) => {
                    tracing::info!(
                        "Resolved audio for {} (itag={}, opus={}, hls={}, len={:?})",
                        tr_audio.video_id, sel.itag, sel.is_opus, sel.is_hls, sel.content_length
                    );
                    let mut hls = if sel.is_hls { Some(sel.url.as_str()) } else { None };
                    let mut dl = download_audio_bytes(&net.http, &sel, hls, 1024 * 1024).await;
                    if dl.is_err() {
                        // Retry via IOS_PRODUCER / WEB_REMIX+QuickJS when CDN throttles or 403s >1 MiB chunks
                        let fallback_sel = {
                            let mut client = net.innertube.lock().await;
                            match client.player_ios_producer(&tr_audio.video_id, high_q, false).await {
                                Ok(s) if s.url != sel.url => Ok(s),
                                _ => client.player_web_remix(&tr_audio.video_id, high_q, true, true).await,
                            }
                        };
                        if let Ok(fb) = fallback_sel {
                            sel = fb;
                            hls = if sel.is_hls { Some(sel.url.as_str()) } else { None };
                            dl = download_audio_bytes(&net.http, &sel, hls, 1024 * 1024).await;
                        }
                    }
                    match dl {
                        Ok(bytes) => {
                            let ext = if sel.is_opus || sel.mime_type.contains("webm") {
                                "webm"
                            } else {
                                "m4a"
                            };
                            let _ = save_cached_audio(&cache_dir, &tr_audio.video_id, ext, &bytes);
                            match ytm_core::audio::decode_bytes_to_stereo_pcm(&bytes, ext) {
                                Ok(decoded) => {
                                    let _ = tx.send(AsyncEvent::AudioDecoded {
                                        generation,
                                        track: tr_audio,
                                        pcm_stereo: decoded.interleaved_stereo,
                                        sample_rate: decoded.sample_rate,
                                        duration_ms: sel.duration_ms.unwrap_or(decoded.duration_ms),
                                        loudness_db: sel.loudness_db,
                                    });
                                }
                                Err(e) => {
                                    let _ = tx.send(AsyncEvent::AudioFailed {
                                        generation,
                                        error: e.to_string(),
                                    });
                                }
                            }
                        }
                        Err(e) => {
                            let _ = tx.send(AsyncEvent::AudioFailed {
                                generation,
                                error: e.to_string(),
                            });
                        }
                    }
                }
                Err(e) => {
                    tracing::warn!("Audio resolve failed for {}: {e}", tr_audio.video_id);
                    let _ = tx.send(AsyncEvent::AudioFailed {
                        generation,
                        error: e.to_string(),
                    });
                }
            }
        });

        // Fetch Lyrics + SponsorBlock + Related + Comments in background
        let tr_meta = track.clone();
        let providers = self.settings.lyric_providers.clone();
        let lyr_cache = self.bridge.cache_dir().join("lyrics");
        let net2 = Arc::clone(&self.net);
        let tx2 = self.ev_tx.clone();
        self.rt.spawn(async move {
            let lyr = fetch_lyrics(
                &net2.http,
                &tr_meta.title,
                &tr_meta.artist_display(),
                tr_meta.album.as_ref().map(|a| a.name.as_str()),
                tr_meta.duration_ms.map(|d| d / 1000),
                &providers,
                Some(lyr_cache.as_path()),
                Some(&tr_meta.video_id),
            )
            .await;
            let _ = tx2.send(AsyncEvent::LyricsLoaded {
                video_id: tr_meta.video_id.clone(),
                result: lyr,
            });

            if skip_sb
                && let Ok(segs) = fetch_skip_segments(&net2.http, &tr_meta.video_id).await
            {
                let _ = tx2.send(AsyncEvent::SponsorSegmentsLoaded {
                    video_id: tr_meta.video_id.clone(),
                    segments: segs,
                });
            }

            let mut client = net2.innertube.lock().await;
            if let Ok(rel) = client
                .next_queue(Some(&tr_meta.video_id), tr_meta.playlist_id.as_deref(), None)
                .await
            {
                let _ = tx2.send(AsyncEvent::RelatedLoaded {
                    video_id: tr_meta.video_id.clone(),
                    tracks: rel,
                });
            }
            if let Ok(cmts) = client.comments(&tr_meta.video_id).await {
                let _ = tx2.send(AsyncEvent::CommentsLoaded {
                    video_id: tr_meta.video_id.clone(),
                    comments: cmts,
                });
            }
        });

        // Update Jam if host
        if let Some(ref h) = self.jam_handle
            && self.jam_state.is_host
        {
            let _ = h.send(JamClientMsg::QueueSync {
                queue: self.queue.items.clone(),
                current_index: self.queue.current_index.unwrap_or(0),
            });
            let _ = h.send(JamClientMsg::Playback {
                playing: true,
                position_ms: 0,
                video_id: Some(track.video_id.clone()),
            });
        }
    }

    pub fn request_image(&mut self, ctx: &egui::Context, url: &str) -> Option<TextureHandle> {
        if let Some(tex) = self.textures.get(url) {
            return Some(tex.clone());
        }
        if let Some((w, h, rgba)) = self.raw_images.get(url).cloned() {
            let img = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            let handle = ctx.load_texture(url, img, TextureOptions::LINEAR);
            self.textures.insert(url.to_string(), handle.clone());
            return Some(handle);
        }
        if self.images_loading.insert(url.to_string()) {
            let u = url.to_string();
            let fetch_url = if u.starts_with("//") {
                format!("https:{u}")
            } else {
                u.clone()
            };
            let http = self.net.http.clone();
            let tx = self.ev_tx.clone();
            self.rt.spawn(async move {
                match http.get(&fetch_url).send().await {
                    Ok(resp) => match resp.bytes().await {
                        Ok(bytes) => match image::load_from_memory(&bytes) {
                            Ok(dyn_img) => {
                                let rgba = dyn_img.to_rgba8();
                                let (w, h) = rgba.dimensions();
                                let _ = tx.send(AsyncEvent::ImageLoaded {
                                    url: u,
                                    w,
                                    h,
                                    rgba: rgba.into_raw(),
                                });
                            }
                            Err(e) => tracing::debug!("Image decode failed for {fetch_url}: {e}"),
                        },
                        Err(e) => tracing::debug!("Image body read failed for {fetch_url}: {e}"),
                    },
                    Err(e) => tracing::debug!("Image GET failed for {fetch_url}: {e}"),
                }
            });
        }
        None
    }

    pub fn download_track(&mut self, track: Track) {
        let net = Arc::clone(&self.net);
        let tx = self.ev_tx.clone();
        let base_dir = self
            .settings
            .download_dir
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| self.bridge.download_dir());
        let format = self.settings.download_format;
        let folder_per_list = self.settings.download_folder_per_list;
        let lyr_mode = self.settings.download_lyrics;
        let existing_lyrics = self.lyrics_by_vid.get(&track.video_id).cloned();

        self.rt.spawn(async move {
            let resolved = {
                let mut c = net.innertube.lock().await;
                c.resolve_audio_stream(&track.video_id, true, false, true).await
            };
            match resolved {
                Ok(sel) => {
                    tracing::info!(
                        "Resolved download audio for {} (itag={}, opus={}, hls={}, len={:?})",
                        track.video_id, sel.itag, sel.is_opus, sel.is_hls, sel.content_length
                    );
                    let hls = if sel.is_hls { Some(sel.url.as_str()) } else { None };
                    match download_audio_bytes(&net.http, &sel, hls, 1024 * 1024).await {
                        Ok(bytes) => {
                            let dest = target_download_path(
                                &base_dir,
                                &track,
                                None,
                                folder_per_list,
                                format,
                                sel.is_opus,
                            );
                            if let Some(p) = dest.parent() {
                                let _ = std::fs::create_dir_all(p);
                            }
                            if let Err(e) = std::fs::write(&dest, &bytes) {
                                let _ = tx.send(AsyncEvent::DownloadFailed(e.to_string()));
                                return;
                            }
                            let cover = match track.thumbnail_url.as_deref() {
                                Some(u) => match net.http.get(u).send().await {
                                    Ok(r) => r.bytes().await.ok().map(|b| b.to_vec()),
                                    Err(_) => None,
                                },
                                None => None,
                            };
                            let _ = tag_downloaded_file(&dest, &track, cover.as_deref(), existing_lyrics.as_ref(), lyr_mode);
                            let item = DownloadItem {
                                video_id: track.video_id.clone(),
                                title: track.title.clone(),
                                artist: track.artist_display(),
                                album: track.album.as_ref().map(|a| a.name.clone()),
                                duration_ms: track.duration_ms,
                                file_path: dest.to_string_lossy().to_string(),
                                cover_path: None,
                                format: if sel.is_opus { "opus".into() } else { "m4a".into() },
                                bytes: bytes.len() as u64,
                                from_playlist_ids: Vec::new(),
                                liked_auto: false,
                                explicit: track.explicit,
                            };
                            let _ = tx.send(AsyncEvent::DownloadDone { track, item });
                        }
                        Err(e) => {
                            let _ = tx.send(AsyncEvent::DownloadFailed(e.to_string()));
                        }
                    }
                }
                Err(e) => {
                    let _ = tx.send(AsyncEvent::DownloadFailed(e.to_string()));
                }
            }
        });
    }

    pub fn toggle_like_current(&mut self, status: LikeStatus, now: f64) {
        let Some(cur) = self.queue.current().cloned() else {
            return;
        };
        let next_status = if cur.like_status == status {
            LikeStatus::Indifferent
        } else {
            status
        };
        if let Some(idx) = self.queue.current_index
            && let Some(item) = self.queue.items.get_mut(idx)
        {
            item.like_status = next_status;
        }
        let net = Arc::clone(&self.net);
        let tx = self.ev_tx.clone();
        let vid = cur.video_id.clone();
        self.rt.spawn(async move {
            let mut client = net.innertube.lock().await;
            if let Err(e) = client.like_track(&vid, next_status).await {
                let _ = tx.send(AsyncEvent::Toast {
                    text: e.to_string(),
                    is_error: true,
                });
            }
        });
        if next_status == LikeStatus::Dislike && self.settings.ratings_skip_disliked {
            let _ = self.queue.advance_next(true);
            self.start_current_track();
            self.push_toast(self.i18n.t("status-disliked"), false, now);
        }
    }

    pub fn toggle_play_pause(&mut self) {
        let playing = self.audio.state.playing.load(std::sync::atomic::Ordering::Relaxed);
        self.audio
            .state
            .playing
            .store(!playing, std::sync::atomic::Ordering::Relaxed);
        if let Some(ref h) = self.jam_handle
            && (self.jam_state.is_host || self.jam_state.allow_control)
        {
            let _ = h.send(JamClientMsg::Playback {
                playing: !playing,
                position_ms: self.audio.state.position_ms.load(std::sync::atomic::Ordering::Relaxed),
                video_id: self.queue.current().map(|t| t.video_id.clone()),
            });
        }
    }

    pub fn seek_to_ms(&mut self, ms: u64) {
        if let Some((ref pcm, sr)) = self.active_pcm_buf {
            let _ = self.audio.play_decoded_stereo(pcm, sr, Some(ms));
        } else {
            self.audio
                .state
                .position_ms
                .store(ms, std::sync::atomic::Ordering::Relaxed);
        }
    }

    pub fn start_recognition(&mut self) {
        self.recognizing = true;
        self.recognition_samples.clear();
        self.recognition_bars = [0.0; 24];
        self.recognized_song = None;
        self.recognition_error = None;
        self.active_sheet = ActiveSheet::Recognize;
        if let Err(e) = self.bridge.start_recognition_capture() {
            self.recognizing = false;
            self.recognition_error = Some(e.to_string());
        }
    }

    pub fn submit_recognition_now(&mut self) {
        self.recognizing = false;
        self.bridge.stop_recognition_capture();
        let samples = std::mem::take(&mut self.recognition_samples);
        if samples.len() < SHAZAM_SAMPLE_RATE as usize {
            self.recognition_error = Some(self.i18n.t("recognize-nothing-playing"));
            return;
        }
        let net = Arc::clone(&self.net);
        let tx = self.ev_tx.clone();
        self.rt.spawn(async move {
            let res = identify_with_shazam(&net.http, &samples).await;
            let mapped = match res {
                Ok(Some(mut song)) => {
                    let q = format!("{} {}", song.title, song.artist);
                    let mut client = net.innertube.lock().await;
                    if let Ok(sr) = client.search(&q, None).await {
                        song.matched_track = sr.top_track.or_else(|| sr.songs.into_iter().next());
                    }
                    Ok(Some(song))
                }
                Ok(None) => Ok(None),
                Err(e) => Err(e.to_string()),
            };
            let _ = tx.send(AsyncEvent::Recognized(mapped));
        });
    }

    pub fn connect_jam_host(&mut self, name: String) {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let ev_tx = self.ev_tx.clone();
        self.rt.spawn(async move {
            match connect_jam(
                JAM_WS_URL,
                JamClientMsg::Host {
                    name,
                    allow_add: true,
                    allow_control: false,
                    order: JamOrder::AsAdded,
                },
                tx,
            )
            .await
            {
                Ok(_h) => {}
                Err(e) => {
                    let _ = ev_tx.send(AsyncEvent::Toast {
                        text: format!("Jam error: {e}"),
                        is_error: true,
                    });
                }
            }
            while let Some(ev) = rx.recv().await {
                let _ = ev_tx.send(AsyncEvent::JamEvent(ev));
            }
        });
    }

    pub fn connect_jam_join(&mut self, code: String, name: String) {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let ev_tx = self.ev_tx.clone();
        self.rt.spawn(async move {
            if let Err(e) = connect_jam(JAM_WS_URL, JamClientMsg::Join { code, name }, tx).await {
                let _ = ev_tx.send(AsyncEvent::Toast {
                    text: format!("Jam error: {e}"),
                    is_error: true,
                });
            }
            while let Some(ev) = rx.recv().await {
                let _ = ev_tx.send(AsyncEvent::JamEvent(ev));
            }
        });
    }

    pub fn discover_cast_speakers(&mut self) {
        let tx = self.ev_tx.clone();
        self.rt.spawn_blocking(move || {
            let list = discover_speakers(std::time::Duration::from_secs(3)).unwrap_or_default();
            let _ = tx.send(AsyncEvent::SpeakersFound(list));
        });
    }

    pub fn trigger_translate_lyrics(&mut self, vid: &str) {
        let Some(lyr) = self.lyrics_by_vid.get(vid) else {
            return;
        };
        let texts: Vec<String> = lyr.lines.iter().map(|l| l.text.clone()).collect();
        let lang = self.settings.translate_into.clone();
        let http = self.net.http.clone();
        let tx = self.ev_tx.clone();
        let video_id = vid.to_string();
        self.rt.spawn(async move {
            if let Ok(translated) = translate_lines(&http, &texts, &lang).await {
                let _ = tx.send(AsyncEvent::LyricsTranslated {
                    video_id,
                    translated,
                });
            }
        });
    }

    /// Pumps background events, Android platform callbacks, SponsorBlock auto-skip, A-B loops,
    /// Scrobbling thresholds, and shader animation each frame.
    pub fn tick(&mut self, ctx: &egui::Context, now: f64, dt: f32) {
        self.ev_tx.set_ctx(ctx);
        self.toasts.retain(|t| t.expires_at > now);

        // Apply Android GameTextInput soft-keyboard updates to active text buffer
        while let Some(ev) = self.bridge.poll_soft_input() {
            if let Some(field) = self.focused_field {
                if let Some(new_txt) = ev.text {
                    *self.field_text_mut(field) = new_txt.clone();
                    if let Some(id) = self.focused_field_id
                        && let Some(mut state) = egui::TextEdit::load_state(ctx, id)
                    {
                        let s = ev.selection_start.min(new_txt.chars().count());
                        let e = ev.selection_end.min(new_txt.chars().count());
                        state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                            egui::text::CCursor::new(s),
                            egui::text::CCursor::new(e),
                        )));
                        state.store(ctx, id);
                    }
                }
                if ev.submit {
                    self.bridge.set_soft_keyboard(false);
                    let submitted = self.field_text(field).to_string();
                    match field {
                        ActiveTextField::Search => self.run_search(submitted),
                        ActiveTextField::JamCode => {
                            let name = self.jam_name_input.clone();
                            let code = submitted.trim().to_string();
                            if !code.is_empty() {
                                self.connect_jam_join(code, name);
                            }
                        }
                        ActiveTextField::SpotifyUrl => self.start_spotify_preview(now),
                        ActiveTextField::ListenBrainzToken => self.connect_listenbrainz(),
                        _ => {}
                    }
                }
                if ev.dismissed {
                    self.focused_field = None;
                }
                ctx.request_repaint();
            }
        }

        // Smooth iOS micro-animation springs for artwork & modal bottom sheets
        let target_art_scale = if self.audio.state.playing.load(std::sync::atomic::Ordering::Relaxed) {
            1.0
        } else {
            0.88
        };
        let alpha = (dt * 12.0).clamp(0.0, 1.0);
        self.np_art_scale += (target_art_scale - self.np_art_scale) * alpha;
        let sheet_target = if self.active_sheet != ActiveSheet::None { 1.0 } else { 0.0 };
        self.sheet_anim += (sheet_target - self.sheet_anim) * (dt * 14.0).clamp(0.0, 1.0);
        if (target_art_scale - self.np_art_scale).abs() > 0.002
            || (sheet_target - self.sheet_anim).abs() > 0.005
        {
            ctx.request_repaint();
        }

        // Drain Android/desktop login cookie results
        if let Some((kind, token_or_cookie)) = self.bridge.poll_login_cookie() {
            match kind {
                LoginKind::YouTubeMusic => self.apply_cookie_login(token_or_cookie, now),
                LoginKind::Spotify => {
                    let _ = self.bridge.write_secret("spotify_dc", &token_or_cookie);
                    self.spotify_cookie_input = token_or_cookie;
                    self.push_toast("Signed in to Spotify", false, now);
                }
                LoginKind::LastFm => {
                    self.complete_lastfm_auth(now);
                }
            }
        }

        // Drain media session transport actions
        for action in self.bridge.poll_media_actions() {
            self.apply_remote_or_media_action(action, now);
        }

        // Drain recognition PCM capture if active
        if self.recognizing {
            if let Some(chunk) = self.bridge.poll_recognition_pcm_16khz()
                && !chunk.is_empty()
            {
                self.recognition_samples.extend_from_slice(&chunk);
                if self.recognition_samples.len() >= 2048 {
                    self.recognition_bars = compute_24_band_meter(
                        &self.recognition_samples,
                        SHAZAM_SAMPLE_RATE as f32,
                    );
                }
                if self.recognition_samples.len() >= SHAZAM_SAMPLE_RATE as usize * 8 {
                    self.submit_recognition_now();
                }
            }
        }

        while let Ok(ev) = self.ev_rx.try_recv() {
            match ev {
                AsyncEvent::HomeLoaded(res) => {
                    self.home_loading = false;
                    match res {
                        Ok(h) => self.home = Some(h),
                        Err(e) => self.push_toast(e, true, now),
                    }
                }
                AsyncEvent::ExploreLoaded(res) => {
                    self.explore_loading = false;
                    match res {
                        Ok(h) => self.explore = Some(h),
                        Err(e) => self.push_toast(e, true, now),
                    }
                }
                AsyncEvent::SearchLoaded(res) => {
                    self.search_loading = false;
                    match res {
                        Ok(s) => self.search_results = Some(s),
                        Err(e) => self.push_toast(e, true, now),
                    }
                }
                AsyncEvent::CollectionLoaded(res) => match res {
                    Ok(c) => {
                        self.collections.insert(c.browse_id.clone(), c);
                    }
                    Err(e) => self.push_toast(e, true, now),
                },
                AsyncEvent::ArtistLoaded(res) => match res {
                    Ok(a) => {
                        self.artists.insert(a.browse_id.clone(), a);
                    }
                    Err(e) => self.push_toast(e, true, now),
                },
                AsyncEvent::AccountLoaded(res) => match res {
                    Ok(a) => self.account = a,
                    Err(e) => self.push_toast(e, true, now),
                },
                AsyncEvent::LyricsLoaded { video_id, result } => {
                    if let Some(r) = result {
                        self.lyrics_by_vid.insert(video_id.clone(), r);
                        if self.settings.show_trans {
                            self.trigger_translate_lyrics(&video_id);
                        }
                    }
                }
                AsyncEvent::LyricsTranslated { video_id, translated } => {
                    if let Some(lyr) = self.lyrics_by_vid.get_mut(&video_id) {
                        for (line, tr) in lyr.lines.iter_mut().zip(translated.into_iter()) {
                            line.translated = Some(tr);
                        }
                    }
                }
                AsyncEvent::CommentsLoaded { video_id, comments } => {
                    self.comments_by_vid.insert(video_id, comments);
                }
                AsyncEvent::RelatedLoaded { video_id, tracks } => {
                    self.related_by_vid.insert(video_id, tracks);
                }
                AsyncEvent::SponsorSegmentsLoaded { video_id, segments } => {
                    self.sponsor_by_vid.insert(video_id, segments);
                }
                AsyncEvent::AudioDecoded {
                    generation,
                    track,
                    pcm_stereo,
                    sample_rate,
                    duration_ms,
                    loudness_db,
                } if generation == self.play_gen => {
                    self.sync_audio_dsp(loudness_db);
                    self.audio.state.duration_ms.store(duration_ms, std::sync::atomic::Ordering::Relaxed);
                    let resume_ms = if self.settings.resume_on_open {
                        self.settings.resume_points.get(&track.video_id).copied()
                    } else {
                        None
                    };
                    self.active_pcm_buf = Some((pcm_stereo.clone(), sample_rate));
                    if let Err(e) = self.audio.play_decoded_stereo(&pcm_stereo, sample_rate, resume_ms) {
                        self.push_toast(e.to_string(), true, now);
                    }
                    self.notify_now_playing(&track);
                }
                AsyncEvent::AudioFailed { generation, error } if generation == self.play_gen => {
                    tracing::warn!("Playback failed: {error}");
                    self.push_toast(format!("Playback error: {error}"), true, now);
                }
                AsyncEvent::AudioDecoded { .. } | AsyncEvent::AudioFailed { .. } => {}
                AsyncEvent::ImageLoaded { url, w, h, rgba } => {
                    self.images_loading.remove(&url);
                    let img = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
                    let handle = ctx.load_texture(url.clone(), img, TextureOptions::LINEAR);
                    self.textures.insert(url.clone(), handle);
                    if self
                        .queue
                        .current()
                        .and_then(|t| t.thumbnail_url.as_deref())
                        == Some(url.as_str())
                    {
                        let pal = extract_palette_from_rgb(&rgba, 4);
                        self.backdrop.set_palette(pal);
                        let mut swap = self.tex_swap.inner.lock();
                        swap.next_a = swap.next_b.take();
                        swap.next_b = Some((w, h, rgba.clone()));
                    }
                    self.raw_images.insert(url, (w, h, rgba));
                }
                AsyncEvent::Recognized(res) => match res {
                    Ok(Some(song)) => self.recognized_song = Some(song),
                    Ok(None) => self.recognition_error = Some("No match found".to_string()),
                    Err(e) => self.recognition_error = Some(e),
                },
                AsyncEvent::DownloadDone { track, item } => {
                    self.downloads.retain(|d| d.video_id != item.video_id);
                    self.downloads.push(item);
                    let _ = save_downloads(&self.bridge.data_dir().join("downloads.json"), &self.downloads);
                    self.push_toast(format!("Downloaded {}", track.title), false, now);
                }
                AsyncEvent::DownloadFailed(e) => self.push_toast(format!("Download failed: {e}"), true, now),
                AsyncEvent::SpeakersFound(s) => self.speakers = s,
                AsyncEvent::Toast { text, is_error } => self.push_toast(text, is_error, now),
                AsyncEvent::ListenBrainzConnected(res) => match res {
                    Ok(user) => {
                        self.settings.listenbrainz_username = Some(user.clone());
                        let _ = self.bridge.write_secret("listenbrainz_token", &self.lb_token_input);
                        self.mark_settings_dirty();
                        self.push_toast(format!("ListenBrainz: {user}"), false, now);
                    }
                    Err(e) => self.push_toast(e, true, now),
                },
                AsyncEvent::LastFmTokenReady { token, url } => {
                    self.pending_lfm_token = Some(token);
                    self.bridge.open_login_webview(LoginKind::LastFm, Some(&url));
                }
                AsyncEvent::LastFmSessionReady(res) => match res {
                    Ok((sk, user)) => {
                        self.settings.lastfm_username = Some(user.clone());
                        let _ = self.bridge.write_secret("lastfm_session", &sk);
                        self.mark_settings_dirty();
                        self.push_toast(format!("Last.fm: {user}"), false, now);
                    }
                    Err(e) => self.push_toast(e, true, now),
                },
                AsyncEvent::SpotifyTransferPreview(res) => match res {
                    Ok(pl) => self.spotify_preview = Some(pl),
                    Err(e) => self.push_toast(e, true, now),
                },
                AsyncEvent::SpotifyMatchesReady(m) => self.spotify_matches = m,
                AsyncEvent::RemoteCmd(act) => self.apply_remote_or_media_action(act.into_media(), now),
                AsyncEvent::JamEvent(ev) => apply_jam_event(&mut self.jam_state, &ev),
            }
        }

        // Check end-of-track / A-B Loop / SponsorBlock / Scrobble
        let pos_ms = self.audio.state.position_ms.load(std::sync::atomic::Ordering::Relaxed);
        let dur_ms = self.audio.state.duration_ms.load(std::sync::atomic::Ordering::Relaxed);

        if let Some(loop_target) = self.queue.ab_loop.check_wrap(pos_ms) {
            self.seek_to_ms(loop_target);
        }

        if let Some(cur) = self.queue.current().cloned() {
            if self.settings.skip_non_music_parts
                && let Some(segs) = self.sponsor_by_vid.get(&cur.video_id)
                && let Some(jump_s) = active_skip_target(segs, pos_ms as f64 / 1000.0)
            {
                self.seek_to_ms((jump_s * 1000.0) as u64);
                self.push_toast("Skipped non-music section", false, now);
            }

            if !self.scrobbled_current && should_scrobble(pos_ms, dur_ms) {
                self.scrobbled_current = true;
                self.submit_scrobble(&cur);
            }
        }

        if self
            .audio
            .state
            .finished
            .swap(false, std::sync::atomic::Ordering::Relaxed)
        {
            if self.queue.advance_next(false).is_some() {
                self.start_current_track();
            } else if self.settings.autoplay
                && let Some(cur) = self.queue.current().cloned()
                && let Some(rel) = self.related_by_vid.get(&cur.video_id).cloned()
                && !rel.is_empty()
            {
                let mut merged = self.queue.items.clone();
                for r in rel {
                    if !merged.iter().any(|x| x.video_id == r.video_id) {
                        merged.push(r);
                    }
                }
                let next_idx = self.queue.items.len();
                if next_idx < merged.len() {
                    self.play_tracks(merged, next_idx);
                }
            }
        }

        // Update Kawarp Shader uniforms smoothly
        let bars = *self.audio.state.spectrum_bars.lock();
        let bass_energy = (bars[0] + bars[1] + bars[2] + bars[3]) * 0.25;
        let theme = self.active_theme();
        let dark_mode = match self.settings.mode {
            ytm_core::settings::AppearanceMode::Light => false,
            _ => true,
        };
        if let Some(url) = self.queue.current().and_then(|c| c.thumbnail_url.clone())
            && self.last_cover_url.as_deref() != Some(url.as_str())
        {
            self.last_cover_url = Some(url.clone());
            let _ = self.request_image(ctx, &url);
        }
        self.backdrop
            .step(dt, bass_energy, theme, self.settings.bg_speed, dark_mode);

        // Throttled Android/OS MediaSession sync + settings save
        if now - self.last_media_sync > 0.5 {
            self.last_media_sync = now;
            if let Some(cur) = self.queue.current() {
                let art_bytes = cur
                    .thumbnail_url
                    .as_ref()
                    .and_then(|u| self.raw_images.get(u))
                    .map(|(_, _, b)| b.clone());
                let playing = self.audio.state.playing.load(std::sync::atomic::Ordering::Relaxed);
                self.bridge.update_media_session(&MediaMetadataSnapshot {
                    title: cur.title.clone(),
                    artist: cur.artist_display(),
                    album: cur.album.as_ref().map(|a| a.name.clone()).unwrap_or_default(),
                    video_id: cur.video_id.clone(),
                    duration_ms: dur_ms,
                    position_ms: pos_ms,
                    playing,
                    artwork_bytes: art_bytes,
                });
            }
        }

        if self.settings_dirty && now - self.last_settings_save > 1.2 {
            self.settings_dirty = false;
            self.last_settings_save = now;
            let _ = self.settings.save(&self.bridge.data_dir().join("settings.json"));
        }
    }

    fn apply_remote_or_media_action(&mut self, act: MediaAction, now: f64) {
        match act {
            MediaAction::Play => {
                self.audio.state.playing.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            MediaAction::Pause => {
                self.audio.state.playing.store(false, std::sync::atomic::Ordering::Relaxed);
            }
            MediaAction::Toggle => self.toggle_play_pause(),
            MediaAction::Next => {
                if self.queue.advance_next(true).is_some() {
                    self.start_current_track();
                }
            }
            MediaAction::Prev => {
                let pos = self.audio.state.position_ms.load(std::sync::atomic::Ordering::Relaxed);
                if let Some((_, restart)) = self.queue.step_previous(pos) {
                    if restart {
                        self.seek_to_ms(0);
                    } else {
                        self.start_current_track();
                    }
                }
            }
            MediaAction::SeekToMs(ms) => self.seek_to_ms(ms),
            MediaAction::Stop => {
                self.audio.state.playing.store(false, std::sync::atomic::Ordering::Relaxed);
            }
            MediaAction::SetVolume(v) => {
                self.settings.volume = v.clamp(0.0, 1.0);
                self.sync_audio_dsp(None);
                self.mark_settings_dirty();
            }
            MediaAction::DeepLink(url) => {
                self.run_search(url);
                self.push_toast("Opened link", false, now);
            }
        }
    }

    fn notify_now_playing(&self, track: &Track) {
        let play = QueuedPlay {
            title: track.title.clone(),
            artist: track.artist_display(),
            album: track.album.as_ref().map(|a| a.name.clone()),
            duration_secs: track.duration_ms.map(|d| d / 1000),
            listened_at: now_unix_secs(),
        };
        if let Some(tok) = self.bridge.read_secret("listenbrainz_token") {
            let http = self.net.http.clone();
            let srv = self.settings.listenbrainz_server.clone();
            let p = play.clone();
            self.rt.spawn(async move {
                let _ = listenbrainz_submit(&http, &srv, &tok, "playing_now", &p).await;
            });
        }
        if let (Some(sk), Some(key), Some(sec)) = (
            self.bridge.read_secret("lastfm_session"),
            self.bridge.read_secret("lastfm_api_key"),
            self.bridge.read_secret("lastfm_api_secret"),
        ) {
            let creds = LastFmCredentials {
                api_key: key,
                api_secret: sec,
                session_key: Some(sk),
                username: self.settings.lastfm_username.clone(),
            };
            let http = self.net.http.clone();
            self.rt.spawn(async move {
                let _ = update_now_playing(&http, &creds, &play).await;
            });
        }
    }

    fn submit_scrobble(&self, track: &Track) {
        let play = QueuedPlay {
            title: track.title.clone(),
            artist: track.artist_display(),
            album: track.album.as_ref().map(|a| a.name.clone()),
            duration_secs: track.duration_ms.map(|d| d / 1000),
            listened_at: self.current_track_started_ms,
        };
        if let Some(tok) = self.bridge.read_secret("listenbrainz_token") {
            let http = self.net.http.clone();
            let srv = self.settings.listenbrainz_server.clone();
            let qpath = self.bridge.data_dir().join("lb_queue.json");
            let p = play.clone();
            self.rt.spawn(async move {
                let mut q = load_queue(&qpath);
                q.push(p.clone());
                if listenbrainz_submit(&http, &srv, &tok, "single", &p).await.is_ok() {
                    let _ = save_queue(&qpath, &[]);
                } else {
                    let _ = save_queue(&qpath, &q);
                }
            });
        }
        if let (Some(sk), Some(key), Some(sec)) = (
            self.bridge.read_secret("lastfm_session"),
            self.bridge.read_secret("lastfm_api_key"),
            self.bridge.read_secret("lastfm_api_secret"),
        ) {
            let creds = LastFmCredentials {
                api_key: key,
                api_secret: sec,
                session_key: Some(sk),
                username: self.settings.lastfm_username.clone(),
            };
            let http = self.net.http.clone();
            let qpath = self.bridge.data_dir().join("lfm_queue.json");
            self.rt.spawn(async move {
                let mut q = load_queue(&qpath);
                q.push(play);
                if scrobble_plays(&http, &creds, &q).await.is_ok() {
                    let _ = save_queue(&qpath, &[]);
                } else {
                    let _ = save_queue(&qpath, &q);
                }
            });
        }
    }

    pub fn connect_listenbrainz(&mut self) {
        let tok = self.lb_token_input.trim().to_string();
        if tok.is_empty() {
            return;
        }
        let srv = self.settings.listenbrainz_server.clone();
        let http = self.net.http.clone();
        let tx = self.ev_tx.clone();
        self.rt.spawn(async move {
            let res = listenbrainz_validate_token(&http, &srv, &tok)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(AsyncEvent::ListenBrainzConnected(res));
        });
    }

    pub fn start_lastfm_auth(&mut self) {
        let key = self.lfm_api_key_input.trim().to_string();
        let sec = self.lfm_api_secret_input.trim().to_string();
        if key.is_empty() || sec.is_empty() {
            return;
        }
        let _ = self.bridge.write_secret("lastfm_api_key", &key);
        let _ = self.bridge.write_secret("lastfm_api_secret", &sec);
        let creds = LastFmCredentials {
            api_key: key.clone(),
            api_secret: sec,
            session_key: None,
            username: None,
        };
        let http = self.net.http.clone();
        let tx = self.ev_tx.clone();
        self.rt.spawn(async move {
            match get_token(&http, &creds).await {
                Ok(tok) => {
                    let url = build_lastfm_auth_url(&key, &tok);
                    let _ = tx.send(AsyncEvent::LastFmTokenReady { token: tok, url });
                }
                Err(e) => {
                    let _ = tx.send(AsyncEvent::Toast {
                        text: e.to_string(),
                        is_error: true,
                    });
                }
            }
        });
    }

    pub fn complete_lastfm_auth(&mut self, now: f64) {
        let Some(tok) = self.pending_lfm_token.take() else {
            return;
        };
        let Some(key) = self.bridge.read_secret("lastfm_api_key") else {
            self.push_toast("Missing Last.fm key", true, now);
            return;
        };
        let Some(sec) = self.bridge.read_secret("lastfm_api_secret") else {
            return;
        };
        let creds = LastFmCredentials {
            api_key: key,
            api_secret: sec,
            session_key: None,
            username: None,
        };
        let http = self.net.http.clone();
        let tx = self.ev_tx.clone();
        self.rt.spawn(async move {
            let res = get_session(&http, &creds, &tok).await.map_err(|e| e.to_string());
            let _ = tx.send(AsyncEvent::LastFmSessionReady(res));
        });
    }

    pub fn start_spotify_preview(&mut self, now: f64) {
        let pid = match parse_spotify_playlist_url(&self.spotify_url_input) {
            Ok(id) => id,
            Err(e) => {
                self.push_toast(e.to_string(), true, now);
                return;
            }
        };
        let http = self.net.http.clone();
        let tx = self.ev_tx.clone();
        let sp_dc = if !self.spotify_cookie_input.trim().is_empty() {
            Some(self.spotify_cookie_input.trim().to_string())
        } else {
            self.bridge.read_secret("spotify_dc")
        };
        self.rt.spawn(async move {
            let url = format!("https://open.spotify.com/embed/playlist/{pid}");
            let mut req = http.get(&url).header("User-Agent", "Mozilla/5.0");
            if let Some(dc) = sp_dc {
                req = req.header("Cookie", format!("sp_dc={dc}"));
            }
            let Ok(resp) = req.send().await else {
                let _ = tx.send(AsyncEvent::SpotifyTransferPreview(Err("Network request failed".into())));
                return;
            };
            let Ok(html) = resp.text().await else {
                let _ = tx.send(AsyncEvent::SpotifyTransferPreview(Err("Unreadable Spotify page".into())));
                return;
            };
            // Parse JSON embedded in __NEXT_DATA__ script tag
            let marker = r#"<script id="__NEXT_DATA__" type="application/json">"#;
            if let Some(s) = html.find(marker)
                && let Some(e) = html[s + marker.len()..].find("</script>")
                && let Ok(val) = serde_json::from_str::<serde_json::Value>(&html[s + marker.len()..s + marker.len() + e])
            {
                let entity = &val["props"]["pageProps"]["state"]["data"]["entity"];
                let name = entity["name"].as_str().unwrap_or("Spotify Playlist").to_string();
                let mut tracks = Vec::new();
                if let Some(arr) = entity["trackList"].as_array() {
                    for item in arr {
                        tracks.push(ytm_core::transfer::SpotifyTrackItem {
                            title: item["title"].as_str().unwrap_or("").to_string(),
                            artists: item["subtitle"]
                                .as_str()
                                .map(|s| vec![s.to_string()])
                                .unwrap_or_default(),
                            album: None,
                            duration_ms: item["duration"].as_u64().unwrap_or(0),
                            is_local: false,
                        });
                    }
                }
                let total = tracks.len();
                let _ = tx.send(AsyncEvent::SpotifyTransferPreview(Ok(SpotifyPlaylistInfo {
                    id: pid,
                    name,
                    total,
                    tracks,
                })));
                return;
            }
            let _ = tx.send(AsyncEvent::SpotifyTransferPreview(Err("Could not read Spotify playlist".into())));
        });
    }

    pub fn match_spotify_tracks(&mut self) {
        let Some(pl) = self.spotify_preview.clone() else {
            return;
        };
        let net = Arc::clone(&self.net);
        let tx = self.ev_tx.clone();
        self.rt.spawn(async move {
            let mut matches = Vec::new();
            for item in pl.tracks {
                let artist = item.artists.join(", ");
                let q = format!("{} {}", item.title, artist);
                let mut client = net.innertube.lock().await;
                let res = client.search(&q, None).await;
                drop(client);
                if let Ok(sr) = res
                    && let Some(cand) = sr.top_track.or_else(|| sr.songs.into_iter().next())
                {
                    let cand_artist = cand.artist_display();
                    let score = ytm_core::transfer::score_track_match(
                        &item.title,
                        &artist,
                        item.duration_ms,
                        &cand.title,
                        &cand_artist,
                        cand.duration_ms,
                    );
                    let status = if score >= 0.72 {
                        ytm_core::transfer::TransferMatchStatus::Matched
                    } else if score >= 0.45 {
                        ytm_core::transfer::TransferMatchStatus::NeedsReview
                    } else {
                        ytm_core::transfer::TransferMatchStatus::NotFound
                    };
                    matches.push(TransferTrackMatch {
                        source: item,
                        status,
                        matched_video_id: Some(cand.video_id),
                        matched_title: Some(cand.title),
                        matched_artist: Some(cand_artist),
                        score,
                    });
                } else {
                    matches.push(TransferTrackMatch {
                        source: item,
                        status: ytm_core::transfer::TransferMatchStatus::NotFound,
                        matched_video_id: None,
                        matched_title: None,
                        matched_artist: None,
                        score: 0.0,
                    });
                }
            }
            let _ = tx.send(AsyncEvent::SpotifyMatchesReady(matches));
        });
    }
}

trait IntoMediaAction {
    fn into_media(self) -> MediaAction;
}
impl IntoMediaAction for RemoteAction {
    fn into_media(self) -> MediaAction {
        match self {
            RemoteAction::Toggle => MediaAction::Toggle,
            RemoteAction::Play => MediaAction::Play,
            RemoteAction::Pause => MediaAction::Pause,
            RemoteAction::Next => MediaAction::Next,
            RemoteAction::Prev => MediaAction::Prev,
            RemoteAction::SeekMs { position_ms } => MediaAction::SeekToMs(position_ms),
            RemoteAction::Volume { value } => MediaAction::SetVolume(value),
        }
    }
}
