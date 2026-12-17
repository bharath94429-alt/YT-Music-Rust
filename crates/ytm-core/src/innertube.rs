use crate::jsc::{EjsChallengeResponse, JsChallengeSolver};
use crate::model::{
    AccountState, AlbumRef, ArtistPage, ArtistRef, AudioStreamSelection, BrowseCard, ChannelInfo,
    CollectionPage, HomePage, HomeShelf, LikeStatus, MoodChip, SearchResults, SongComment, Track,
    TrackKind,
};
use anyhow::{Context, Result, anyhow};
use reqwest::header::{AUTHORIZATION, COOKIE, HeaderMap, HeaderValue, ORIGIN, REFERER, USER_AGENT};
use serde_json::{Value, json};
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

pub const YTM_ORIGIN: &str = "https://music.youtube.com";
pub const WEB_REMIX_CLIENT_NAME: &str = "67";
pub const DEFAULT_WEB_REMIX_VERSION: &str = "1.20261006.10.00";
pub const ANDROID_VR_CLIENT_VERSION: &str = "1.73.21";
pub const IOS_CLIENT_VERSION: &str = "20.10.4";
pub const IOS_PRODUCER_CLIENT_VERSION: &str = "920.147.945";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaLink {
    Video {
        video_id: String,
        playlist_id: Option<String>,
    },
    Playlist(String),
    Browse(String),
}

pub fn parse_media_link(input: &str) -> Option<MediaLink> {
    let trimmed = input.trim();
    if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
        return None;
    }
    let url = url::Url::parse(trimmed).ok()?;
    let host = url.host_str()?;
    if !(host.contains("youtube.com") || host == "youtu.be") {
        return None;
    }
    if host == "youtu.be" {
        let vid = url.path_segments()?.next()?.trim();
        if !vid.is_empty() {
            let list = url
                .query_pairs()
                .find(|(k, _)| k == "list")
                .map(|(_, v)| v.to_string());
            return Some(MediaLink::Video {
                video_id: vid.to_string(),
                playlist_id: list,
            });
        }
    }
    let v = url.query_pairs().find(|(k, _)| k == "v").map(|(_, v)| v.to_string());
    let list = url.query_pairs().find(|(k, _)| k == "list").map(|(_, v)| v.to_string());
    if let Some(video_id) = v
        && !video_id.is_empty()
    {
        return Some(MediaLink::Video {
            video_id,
            playlist_id: list,
        });
    }
    if let Some(pid) = list
        && !pid.is_empty()
    {
        return Some(MediaLink::Playlist(pid));
    }
    let segs: Vec<&str> = url.path_segments()?.collect();
    if segs.len() >= 2 && (segs[0] == "browse" || segs[0] == "channel") && !segs[1].is_empty() {
        return Some(MediaLink::Browse(segs[1].to_string()));
    }
    None
}

#[derive(Debug, Clone)]
pub struct AuthCookies {
    pub raw_cookie: String,
    pub sapisid: String,
    pub one_p_apisid: Option<String>,
    pub three_p_apisid: Option<String>,
    pub visitor_data: Option<String>,
    pub auth_user: Option<String>,
    pub page_id: Option<String>,
}

impl AuthCookies {
    pub fn from_cookie_header(cookie_header: &str) -> Result<Self> {
        let mut sapisid = None;
        let mut one_p = None;
        let mut three_p = None;
        for part in cookie_header.split(';') {
            let trimmed = part.trim();
            if let Some((k, v)) = trimmed.split_once('=') {
                let key = k.trim();
                let val = v.trim().to_string();
                match key {
                    "SAPISID" => sapisid = Some(val),
                    "__Secure-1PAPISID" => one_p = Some(val),
                    "__Secure-3PAPISID" => three_p = Some(val),
                    _ => {}
                }
            }
        }
        let primary = sapisid
            .or_else(|| three_p.clone())
            .or_else(|| one_p.clone())
            .ok_or_else(|| anyhow!("these cookies have no SAPISID cookie"))?;
        Ok(Self {
            raw_cookie: cookie_header.trim().to_string(),
            sapisid: primary,
            one_p_apisid: one_p,
            three_p_apisid: three_p,
            visitor_data: None,
            auth_user: Some("0".to_string()),
            page_id: None,
        })
    }

    pub fn sapisid_authorization(&self, unix_secs: u64, origin: &str) -> String {
        let mut parts = vec![format!(
            "SAPISIDHASH {}",
            hash_sapisid(unix_secs, &self.sapisid, origin)
        )];
        if let Some(ref p1) = self.one_p_apisid {
            parts.push(format!("SAPISID1PHASH {}", hash_sapisid(unix_secs, p1, origin)));
        }
        if let Some(ref p3) = self.three_p_apisid {
            parts.push(format!("SAPISID3PHASH {}", hash_sapisid(unix_secs, p3, origin)));
        }
        parts.join(" ")
    }
}

pub fn hash_sapisid(unix_secs: u64, sapisid: &str, origin: &str) -> String {
    let mut hasher = Sha1::new();
    hasher.update(format!("{unix_secs} {sapisid} {origin}").as_bytes());
    let digest = hex::encode(hasher.finalize());
    format!("{unix_secs}_{digest}")
}

pub struct InnertubeClient {
    http: reqwest::Client,
    pub hl: String,
    pub gl: String,
    pub restricted_mode: bool,
    pub visitor_data: Option<String>,
    pub client_version: String,
    pub auth: Option<AuthCookies>,
    cached_player_js: Option<(String, Option<u64>)>,
}

impl InnertubeClient {
    pub fn new(http: reqwest::Client) -> Self {
        Self {
            http,
            hl: "en".to_string(),
            gl: "US".to_string(),
            restricted_mode: false,
            visitor_data: None,
            client_version: DEFAULT_WEB_REMIX_VERSION.to_string(),
            auth: None,
            cached_player_js: None,
        }
    }

    pub async fn ensure_visitor_data(&mut self) -> Result<String> {
        if let Some(ref v) = self.visitor_data
            && !v.is_empty()
        {
            return Ok(v.clone());
        }
        let html = self
            .http
            .get(YTM_ORIGIN)
            .header(
                USER_AGENT,
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Safari/537.36",
            )
            .header(COOKIE, "SOCS=CAISAiAD")
            .send()
            .await?
            .text()
            .await?;

        if let Some(ver) = extract_json_str(&html, "\"INNERTUBE_CLIENT_VERSION\":\"") {
            self.client_version = ver;
        }
        if let Some(vd) = extract_json_str(&html, "\"VISITOR_DATA\":\"")
            .or_else(|| extract_json_str(&html, "\"visitorData\":\""))
        {
            self.visitor_data = Some(vd.clone());
            return Ok(vd);
        }
        // Try visitor_id endpoint fallback via browse FEmusic_home
        let body = json!({ "context": self.web_remix_context(None) });
        let val = self
            .post_web_remix("https://music.youtube.com/youtubei/v1/browse?prettyPrint=false", &body)
            .await?;
        let vd = val["responseContext"]["visitorData"]
            .as_str()
            .unwrap_or("")
            .to_string();
        if !vd.is_empty() {
            self.visitor_data = Some(vd.clone());
        }
        Ok(vd)
    }

    fn web_remix_context(&self, visitor: Option<&str>) -> Value {
        let mut client = json!({
            "clientName": "WEB_REMIX",
            "clientVersion": self.client_version,
            "hl": self.hl,
            "gl": self.gl,
            "platform": "DESKTOP",
            "originalUrl": YTM_ORIGIN,
        });
        if let Some(vd) = visitor.or(self.visitor_data.as_deref())
            && !vd.is_empty()
        {
            client["visitorData"] = Value::String(vd.to_string());
        }
        let mut ctx = json!({
            "client": client,
            "user": {
                "enableSafetyMode": self.restricted_mode
            }
        });
        if let Some(ref auth) = self.auth
            && let Some(ref page_id) = auth.page_id
        {
            ctx["user"]["onBehalfOfUser"] = Value::String(page_id.clone());
        }
        ctx
    }

    fn auth_headers(&self) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(ORIGIN, HeaderValue::from_static(YTM_ORIGIN));
        headers.insert(REFERER, HeaderValue::from_static("https://music.youtube.com/"));
        headers.insert(
            "X-YouTube-Client-Name",
            HeaderValue::from_static(WEB_REMIX_CLIENT_NAME),
        );
        if let Ok(v) = HeaderValue::from_str(&self.client_version) {
            headers.insert("X-YouTube-Client-Version", v);
        }
        if let Some(ref vd) = self.visitor_data
            && let Ok(v) = HeaderValue::from_str(vd)
        {
            headers.insert("X-Goog-Visitor-Id", v);
        }
        if let Some(ref auth) = self.auth {
            let secs = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            if let Ok(v) = HeaderValue::from_str(&auth.sapisid_authorization(secs, YTM_ORIGIN)) {
                headers.insert(AUTHORIZATION, v);
            }
            if let Ok(v) = HeaderValue::from_str(&auth.raw_cookie) {
                headers.insert(COOKIE, v);
            }
            headers.insert("X-Origin", HeaderValue::from_static(YTM_ORIGIN));
            if let Some(ref au) = auth.auth_user
                && let Ok(v) = HeaderValue::from_str(au)
            {
                headers.insert("X-Goog-AuthUser", v);
            }
        }
        headers
    }

    async fn post_web_remix(&self, url: &str, body: &Value) -> Result<Value> {
        let resp = self
            .http
            .post(url)
            .headers(self.auth_headers())
            .header(
                USER_AGENT,
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Safari/537.36",
            )
            .json(body)
            .send()
            .await?;
        let status = resp.status();
        let text = resp.text().await?;
        if !status.is_success() {
            return Err(anyhow!("HTTP {status}: {text}"));
        }
        Ok(serde_json::from_str(&text)?)
    }

    pub async fn browse(&mut self, browse_id: &str, params: Option<&str>) -> Result<Value> {
        let _ = self.ensure_visitor_data().await;
        let mut body = json!({
            "context": self.web_remix_context(None),
            "browseId": browse_id,
        });
        if let Some(p) = params {
            body["params"] = Value::String(p.to_string());
        }
        self.post_web_remix(
            "https://music.youtube.com/youtubei/v1/browse?prettyPrint=false",
            &body,
        )
        .await
    }

    pub async fn browse_continuation(&mut self, continuation: &str) -> Result<Value> {
        let _ = self.ensure_visitor_data().await;
        let url = format!(
            "https://music.youtube.com/youtubei/v1/browse?continuation={}&prettyPrint=false",
            url::form_urlencoded::byte_serialize(continuation.as_bytes()).collect::<String>()
        );
        let body = json!({ "context": self.web_remix_context(None) });
        self.post_web_remix(&url, &body).await
    }

    pub async fn home(&mut self, params: Option<&str>) -> Result<HomePage> {
        let raw = self.browse("FEmusic_home", params).await?;
        Ok(parse_home_page(&raw))
    }

    pub async fn explore(&mut self) -> Result<HomePage> {
        let raw = self.browse("FEmusic_explore", None).await?;
        Ok(parse_home_page(&raw))
    }

    pub async fn search(&mut self, query: &str, params: Option<&str>) -> Result<SearchResults> {
        let _ = self.ensure_visitor_data().await;
        let mut body = json!({
            "context": self.web_remix_context(None),
            "query": query,
        });
        if let Some(p) = params {
            body["params"] = Value::String(p.to_string());
        }
        let raw = self
            .post_web_remix(
                "https://music.youtube.com/youtubei/v1/search?prettyPrint=false",
                &body,
            )
            .await?;
        Ok(parse_search_results(query, &raw))
    }

    pub async fn search_suggestions(&mut self, input: &str) -> Result<Vec<String>> {
        let _ = self.ensure_visitor_data().await;
        let body = json!({
            "context": self.web_remix_context(None),
            "input": input,
        });
        let raw = self
            .post_web_remix(
                "https://music.youtube.com/youtubei/v1/music/get_search_suggestions?prettyPrint=false",
                &body,
            )
            .await?;
        let mut out = Vec::new();
        collect_search_suggestions(&raw, &mut out);
        Ok(out)
    }

    pub async fn next_queue(
        &mut self,
        video_id: Option<&str>,
        playlist_id: Option<&str>,
        params: Option<&str>,
    ) -> Result<Vec<Track>> {
        let _ = self.ensure_visitor_data().await;
        let mut body = json!({
            "context": self.web_remix_context(None),
            "enablePersistentPlaylistPanel": true,
            "isAudioOnly": true,
        });
        if let Some(v) = video_id {
            body["videoId"] = Value::String(v.to_string());
        }
        if let Some(pl) = playlist_id {
            body["playlistId"] = Value::String(pl.to_string());
        }
        if let Some(p) = params {
            body["params"] = Value::String(p.to_string());
        }
        let raw = self
            .post_web_remix(
                "https://music.youtube.com/youtubei/v1/next?prettyPrint=false",
                &body,
            )
            .await?;
        let mut tracks = Vec::new();
        collect_watch_next_tracks(&raw, &mut tracks);
        Ok(tracks)
    }

    pub async fn collection(&mut self, browse_id: &str) -> Result<CollectionPage> {
        let raw = self.browse(browse_id, None).await?;
        Ok(parse_collection_page(browse_id, &raw))
    }

    pub async fn artist(&mut self, browse_id: &str) -> Result<ArtistPage> {
        let raw = self.browse(browse_id, None).await?;
        Ok(parse_artist_page(browse_id, &raw))
    }

    pub async fn like_track(&mut self, video_id: &str, status: LikeStatus) -> Result<()> {
        if self.auth.is_none() {
            return Err(anyhow!("sign in required"));
        }
        let endpoint = match status {
            LikeStatus::Like => "https://music.youtube.com/youtubei/v1/like/like?prettyPrint=false",
            LikeStatus::Dislike => {
                "https://music.youtube.com/youtubei/v1/like/dislike?prettyPrint=false"
            }
            LikeStatus::Indifferent => {
                "https://music.youtube.com/youtubei/v1/like/removelike?prettyPrint=false"
            }
        };
        let body = json!({
            "context": self.web_remix_context(None),
            "target": { "videoId": video_id },
        });
        self.post_web_remix(endpoint, &body).await?;
        Ok(())
    }

    pub async fn account_menu(&mut self) -> Result<AccountState> {
        if self.auth.is_none() {
            return Ok(AccountState::default());
        }
        let body = json!({
            "context": self.web_remix_context(None),
            "deviceTheme": "DEVICE_THEME_SELECTED",
            "userInterfaceTheme": "USER_INTERFACE_THEME_DARK",
        });
        let raw = self
            .post_web_remix(
                "https://music.youtube.com/youtubei/v1/account/account_menu?prettyPrint=false",
                &body,
            )
            .await?;
        let mut state = AccountState {
            signed_in: true,
            visitor_data: self.visitor_data.clone(),
            ..Default::default()
        };
        extract_account_info(&raw, &mut state);
        Ok(state)
    }

    pub async fn list_channels(&mut self) -> Result<Vec<ChannelInfo>> {
        if self.auth.is_none() {
            return Ok(Vec::new());
        }
        let body = json!({ "context": self.web_remix_context(None) });
        let raw = self
            .post_web_remix(
                "https://music.youtube.com/youtubei/v1/account/accounts_list?prettyPrint=false",
                &body,
            )
            .await?;
        let mut channels = Vec::new();
        collect_channels(&raw, &mut channels);
        Ok(channels)
    }

    /// Resolves playable audio stream URL(s) using `IOS_PRODUCER` first, then `IOS`, `ANDROID_VR`, and `WEB_REMIX` + QuickJS.
    pub async fn resolve_audio_stream(
        &mut self,
        video_id: &str,
        high_quality: bool,
        prefer_opus: bool,
        use_js_solver: bool,
    ) -> Result<AudioStreamSelection> {
        // 1. IOS_PRODUCER player request (reliable past 1 MiB + HLS itag 234 fallback, zero cipher challenges)
        match self
            .player_ios_producer(video_id, high_quality, prefer_opus)
            .await
        {
            Ok(sel) => return Ok(sel),
            Err(e) => {
                tracing::debug!("IOS_PRODUCER player fallback for {video_id}: {e}");
            }
        }

        // 2. IOS player request (direct CDN URLs across AAC + Opus without WEB_REMIX visitorData poisoning)
        match self.player_ios(video_id, high_quality, prefer_opus).await {
            Ok(sel) => return Ok(sel),
            Err(e) => {
                tracing::debug!("IOS player fallback for {video_id}: {e}");
            }
        }

        let _ = self.ensure_visitor_data().await;
        // 3. ANDROID_VR player request (Pico A8110, unencrypted direct URLs when available)
        match self.player_android_vr(video_id, high_quality, prefer_opus).await {
            Ok(sel) => return Ok(sel),
            Err(e) => {
                tracing::debug!("ANDROID_VR player fallback for {video_id}: {e}");
            }
        }

        // 4. WEB_REMIX player + signatureTimestamp + QuickJS signatureCipher/n-challenge solver
        self.player_web_remix(video_id, high_quality, prefer_opus, use_js_solver)
            .await
    }

    async fn player_ios(
        &self,
        video_id: &str,
        high_quality: bool,
        prefer_opus: bool,
    ) -> Result<AudioStreamSelection> {
        let client_obj = json!({
            "clientName": "IOS",
            "clientVersion": IOS_CLIENT_VERSION,
            "deviceMake": "Apple",
            "deviceModel": "iPhone16,2",
            "osName": "iOS",
            "osVersion": "18.3.2.22D82",
            "hl": self.hl,
            "gl": self.gl,
        });
        let body = json!({
            "context": { "client": client_obj },
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true,
        });
        let resp = self
            .http
            .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
            .header(
                USER_AGENT,
                "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
            )
            .header("X-YouTube-Client-Name", "5")
            .header("X-YouTube-Client-Version", IOS_CLIENT_VERSION)
            .json(&body)
            .send()
            .await?;
        let val: Value = resp.json().await?;
        select_best_audio_format(&val, high_quality, prefer_opus, None)
    }

    pub async fn player_ios_producer(
        &self,
        video_id: &str,
        high_quality: bool,
        prefer_opus: bool,
    ) -> Result<AudioStreamSelection> {
        let client_obj = json!({
            "clientName": "IOS_PRODUCER",
            "clientVersion": "0.147.945",
            "deviceMake": "Apple",
            "deviceModel": "iPhone16,2",
            "osName": "iPhone",
            "osVersion": "18.3.2.22D82",
            "hl": self.hl,
            "gl": self.gl,
        });
        let body = json!({
            "context": { "client": client_obj },
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true,
        });
        let resp = self
            .http
            .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
            .header(
                USER_AGENT,
                "com.google.ios.youtubeproducer/0.147.945 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
            )
            .header("X-YouTube-Client-Name", "92")
            .header("X-YouTube-Client-Version", "0.147.945")
            .json(&body)
            .send()
            .await?;
        let val: Value = resp.json().await?;
        select_best_audio_format(&val, high_quality, prefer_opus, None)
    }

    async fn player_android_vr(
        &self,
        video_id: &str,
        high_quality: bool,
        prefer_opus: bool,
    ) -> Result<AudioStreamSelection> {
        let mut client_obj = json!({
            "clientName": "ANDROID_VR",
            "clientVersion": ANDROID_VR_CLIENT_VERSION,
            "deviceMake": "Pico",
            "deviceModel": "A8110",
            "osName": "Android",
            "osVersion": "10",
            "androidSdkVersion": 29,
            "hl": self.hl,
            "gl": self.gl,
        });
        if let Some(ref vd) = self.visitor_data
            && !vd.is_empty()
        {
            client_obj["visitorData"] = Value::String(vd.clone());
        }
        let body = json!({
            "context": { "client": client_obj },
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true,
        });
        let mut req = self
            .http
            .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
            .header(USER_AGENT, "com.google.android.apps.youtube.vr.pico/1.73.21 (Linux; U; Android 10; A8110 Build/QKQ1) gzip")
            .header("X-YouTube-Client-Name", "28")
            .header("X-YouTube-Client-Version", ANDROID_VR_CLIENT_VERSION);
        if let Some(ref vd) = self.visitor_data
            && !vd.is_empty()
        {
            req = req.header("X-Goog-Visitor-Id", vd.as_str());
        }
        let resp = req.json(&body).send().await?;
        let val: Value = resp.json().await?;
        select_best_audio_format(&val, high_quality, prefer_opus, None)
    }

    async fn ensure_player_js(&mut self) -> Result<(String, Option<u64>)> {
        if let Some(ref cached) = self.cached_player_js {
            return Ok(cached.clone());
        }
        let js = self.fetch_current_player_js().await?;
        let sts = extract_signature_timestamp(&js);
        self.cached_player_js = Some((js.clone(), sts));
        Ok((js, sts))
    }

    pub async fn player_web_remix(
        &mut self,
        video_id: &str,
        high_quality: bool,
        prefer_opus: bool,
        use_js_solver: bool,
    ) -> Result<AudioStreamSelection> {
        let _ = self.ensure_visitor_data().await;
        let cached_js = self.ensure_player_js().await.ok();
        let sts = cached_js.as_ref().and_then(|(_, s)| *s);
        let mut body = json!({
            "context": self.web_remix_context(None),
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true,
        });
        if let Some(s) = sts {
            body["playbackContext"] = json!({
                "contentPlaybackContext": { "signatureTimestamp": s }
            });
        }
        let val = self
            .post_web_remix(
                "https://music.youtube.com/youtubei/v1/player?prettyPrint=false",
                &body,
            )
            .await?;
        let player_js_cache = if use_js_solver && needs_js_solver(&val) {
            cached_js.map(|(js, _)| js)
        } else {
            None
        };
        // Instantiate QuickJS after all `.await` points so the future stays `Send`.
        let local_solver = if player_js_cache.is_some() {
            JsChallengeSolver::new().ok()
        } else {
            None
        };
        let solve_ctx = match (local_solver.as_ref(), player_js_cache.as_deref()) {
            (Some(s), Some(js)) => Some((s, js)),
            _ => None,
        };
        select_best_audio_format(&val, high_quality, prefer_opus, solve_ctx)
    }

    async fn fetch_current_player_js(&self) -> Result<String> {
        let iframe_api = self
            .http
            .get("https://www.youtube.com/iframe_api")
            .send()
            .await?
            .text()
            .await?;
        let normalized = iframe_api.replace("\\/", "/");
        let idx = normalized
            .find("/s/player/")
            .context("no player version in iframe_api")?;
        let rest = &normalized[idx + "/s/player/".len()..];
        let version = rest
            .split('/')
            .next()
            .filter(|s| !s.is_empty())
            .context("empty player version in iframe_api")?;
        let base_js_url = format!(
            "https://www.youtube.com/s/player/{version}/player_ias.vflset/en_US/base.js"
        );
        Ok(self.http.get(base_js_url).send().await?.text().await?)
    }

    pub async fn comments(&mut self, video_id: &str) -> Result<Vec<SongComment>> {
        let _ = self.ensure_visitor_data().await;
        let next_raw = self
            .post_web_remix(
                "https://music.youtube.com/youtubei/v1/next?prettyPrint=false",
                &json!({
                    "context": self.web_remix_context(None),
                    "videoId": video_id,
                }),
            )
            .await?;
        let Some(token) = find_first_string_key(&next_raw, "continuation") else {
            return Ok(Vec::new());
        };
        let comments_raw = self.browse_continuation(&token).await?;
        let mut out = Vec::new();
        collect_comments(&comments_raw, &mut out);
        Ok(out)
    }
}

fn needs_js_solver(player: &Value) -> bool {
    let Some(formats) = player["streamingData"]["adaptiveFormats"].as_array() else {
        return false;
    };
    formats.iter().any(|f| {
        f["signatureCipher"].is_string()
            || f["url"]
                .as_str()
                .map(|u| u.contains("&n=") || u.contains("?n="))
                .unwrap_or(false)
    })
}

fn select_best_audio_format(
    player: &Value,
    high_quality: bool,
    prefer_opus: bool,
    solver: Option<(&JsChallengeSolver, &str)>,
) -> Result<AudioStreamSelection> {
    let status = player["playabilityStatus"]["status"].as_str().unwrap_or("");
    if status != "OK" && !status.is_empty() {
        let reason = player["playabilityStatus"]["reason"]
            .as_str()
            .unwrap_or(status);
        return Err(anyhow!("playability {status}: {reason}"));
    }

    let loudness_db = player["playerConfig"]["audioConfig"]["loudnessDb"]
        .as_f64()
        .or_else(|| player["playerConfig"]["audioConfig"]["trackAbsoluteLoudnessLkfs"].as_f64())
        .map(|v| v as f32);

    let formats = player["streamingData"]["adaptiveFormats"]
        .as_array()
        .context("missing adaptiveFormats")?;

    let mut audio_formats: Vec<&Value> = formats
        .iter()
        .filter(|f| {
            f["mimeType"]
                .as_str()
                .map(|m| m.starts_with("audio/"))
                .unwrap_or(false)
        })
        .collect();

    if audio_formats.is_empty() {
        if let Some(hls) = player["streamingData"]["hlsManifestUrl"].as_str() {
            return Ok(AudioStreamSelection {
                url: hls.to_string(),
                mime_type: "application/x-mpegURL".to_string(),
                bitrate: 256_000,
                itag: 234,
                is_hls: true,
                is_opus: false,
                loudness_db,
                content_length: None,
                duration_ms: None,
                hls_fallback_url: Some(hls.to_string()),
            });
        }
        return Err(anyhow!("no audio adaptiveFormats found"));
    }

    audio_formats.sort_by_key(|f| {
        let mime = f["mimeType"].as_str().unwrap_or("");
        let is_opus = mime.contains("opus");
        let bitrate = f["bitrate"].as_u64().unwrap_or(0);
        let codec_score = if prefer_opus == is_opus { 1 } else { 0 };
        let quality_score = if high_quality {
            bitrate
        } else {
            1_000_000u64.saturating_sub(bitrate.abs_diff(135_000))
        };
        (codec_score, quality_score)
    });

    let chosen = audio_formats.last().copied().context("empty audio list")?;
    let mut final_url = if let Some(u) = chosen["url"].as_str() {
        u.to_string()
    } else if let Some(cipher) = chosen["signatureCipher"].as_str() {
        let mut params: HashMap<String, String> = url::form_urlencoded::parse(cipher.as_bytes())
            .into_owned()
            .collect();
        let raw_url = params.remove("url").context("cipher missing url")?;
        let sig = params.remove("s").context("cipher missing s")?;
        let sp = params.remove("sp").unwrap_or_else(|| "signature".to_string());
        let (js_solver, player_js) = solver.context("signatureCipher needs JS solver")?;
        let n_opt = url::Url::parse(&raw_url)
            .ok()
            .and_then(|u| u.query_pairs().find(|(k, _)| k == "n").map(|(_, v)| v.into_owned()));
        let n_slice: Vec<&str> = n_opt.as_deref().into_iter().collect();
        let solved = js_solver.solve_player(player_js, &n_slice, &[&sig])?;
        let mut dec_sig = None;
        let mut new_n = None;
        for r in &solved.responses {
            if let EjsChallengeResponse::Result { data } = r {
                if let Some(v) = data.get(&sig) {
                    dec_sig = Some(v.clone());
                }
                if let Some(ref n_orig) = n_opt
                    && let Some(nv) = data.get(n_orig)
                {
                    new_n = Some(nv.clone());
                }
            }
        }
        let dec_sig = dec_sig.context("failed to solve signature challenge")?;
        let sep = if raw_url.contains('?') { '&' } else { '?' };
        let mut assembled = format!(
            "{raw_url}{sep}{sp}={}",
            url::form_urlencoded::byte_serialize(dec_sig.as_bytes()).collect::<String>()
        );
        if let (Some(n_orig), Some(nv)) = (n_opt, new_n)
            && let Ok(mut parsed) = url::Url::parse(&assembled)
        {
            let pairs: Vec<(String, String)> = parsed
                .query_pairs()
                .map(|(k, v)| {
                    if k == "n" && v == n_orig {
                        (k.into_owned(), nv.clone())
                    } else {
                        (k.into_owned(), v.into_owned())
                    }
                })
                .collect();
            parsed.query_pairs_mut().clear().extend_pairs(pairs);
            assembled = parsed.to_string();
        }
        assembled
    } else {
        return Err(anyhow!("format missing url and signatureCipher"));
    };

    // Solve `n` throttling parameter if URL wasn't already handled via signatureCipher above
    if chosen["url"].is_string()
        && let Ok(mut parsed) = url::Url::parse(&final_url)
        && let Some((_, n_val)) = parsed.query_pairs().find(|(k, _)| k == "n")
    {
        let n_str = n_val.into_owned();
        if let Some((js_solver, player_js)) = solver
            && let Ok(solved) = js_solver.solve_player(player_js, &[&n_str], &[])
            && let Some(EjsChallengeResponse::Result { data }) = solved.responses.first()
            && let Some(new_n) = data.get(&n_str)
        {
            let pairs: Vec<(String, String)> = parsed
                .query_pairs()
                .map(|(k, v)| {
                    if k == "n" {
                        (k.into_owned(), new_n.clone())
                    } else {
                        (k.into_owned(), v.into_owned())
                    }
                })
                .collect();
            parsed.query_pairs_mut().clear().extend_pairs(pairs);
            final_url = parsed.to_string();
        }
    }

    let mime = chosen["mimeType"].as_str().unwrap_or("audio/mp4").to_string();
    let hls_fallback_url = player["streamingData"]["hlsManifestUrl"]
        .as_str()
        .map(str::to_string);
    Ok(AudioStreamSelection {
        url: final_url,
        is_opus: mime.contains("opus"),
        mime_type: mime,
        bitrate: chosen["bitrate"].as_u64().unwrap_or(128_000),
        itag: chosen["itag"].as_u64().unwrap_or(0) as u32,
        is_hls: false,
        loudness_db,
        content_length: chosen["contentLength"].as_str().and_then(|s| s.parse().ok()),
        duration_ms: chosen["approxDurationMs"].as_str().and_then(|s| s.parse().ok()),
        hls_fallback_url,
    })
}

fn extract_signature_timestamp(js: &str) -> Option<u64> {
    let idx = js.find("signatureTimestamp:")?;
    let tail = &js[idx + "signatureTimestamp:".len()..];
    let digits: String = tail.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

fn extract_json_str(haystack: &str, key_prefix: &str) -> Option<String> {
    let idx = haystack.find(key_prefix)?;
    let rest = &haystack[idx + key_prefix.len()..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn text_runs(val: &Value) -> String {
    if let Some(s) = val["simpleText"].as_str() {
        return s.to_string();
    }
    val["runs"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|r| r["text"].as_str())
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_default()
}

fn best_thumbnail(val: &Value) -> Option<String> {
    let arr = val["thumbnails"]
        .as_array()
        .or_else(|| val["musicThumbnailRenderer"]["thumbnail"]["thumbnails"].as_array())
        .or_else(|| val["croppedSquareThumbnailRenderer"]["thumbnail"]["thumbnails"].as_array())
        .or_else(|| val["thumbnail"]["thumbnails"].as_array())
        .or_else(|| val["thumbnail"]["musicThumbnailRenderer"]["thumbnail"]["thumbnails"].as_array())?;
    arr.last()
        .and_then(|t| t["url"].as_str())
        .map(|s| s.to_string())
}

pub fn parse_home_page(raw: &Value) -> HomePage {
    let mut page = HomePage::default();
    let tabs = raw["contents"]["singleColumnBrowseResultsRenderer"]["tabs"].as_array();
    let Some(content) = tabs
        .and_then(|t| t.first())
        .map(|t| &t["tabRenderer"]["content"]["sectionListRenderer"])
    else {
        return page;
    };

    if let Some(chips) = content["header"]["chipCloudRenderer"]["chips"].as_array() {
        for c in chips {
            let r = &c["chipCloudChipRenderer"];
            let title = text_runs(&r["text"]);
            if let Some(params) = r["navigationEndpoint"]["browseEndpoint"]["params"].as_str() {
                page.chips.push(MoodChip {
                    title,
                    params: params.to_string(),
                    selected: r["isSelected"].as_bool().unwrap_or(false),
                });
            }
        }
    }

    if let Some(sections) = content["contents"].as_array() {
        for sec in sections {
            if let Some(car) = sec.get("musicCarouselShelfRenderer") {
                let mut shelf = HomeShelf::default();
                let hdr = &car["header"]["musicCarouselShelfBasicHeaderRenderer"];
                shelf.title = text_runs(&hdr["title"]);
                let strap = text_runs(&hdr["strapline"]);
                if !strap.is_empty() {
                    shelf.strapline = Some(strap);
                }
                shelf.more_browse_id =
                    hdr["moreContentButton"]["buttonRenderer"]["navigationEndpoint"]["browseEndpoint"]
                        ["browseId"]
                        .as_str()
                        .map(|s| s.to_string());
                if let Some(items) = car["contents"].as_array() {
                    for item in items {
                        if let Some(two) = item.get("musicTwoRowItemRenderer") {
                            shelf.items.push(parse_two_row_card(two));
                        } else if let Some(resp) = item.get("musicResponsiveListItemRenderer")
                            && let Some(t) = parse_responsive_track(resp)
                        {
                            shelf.songs.push(t);
                        } else if let Some(mr) = item.get("musicMultiRowListItemRenderer")
                            && let Some(t) = parse_multi_row_track(mr)
                        {
                            shelf.songs.push(t);
                        } else if let Some(btn) = item.get("musicNavigationButtonRenderer") {
                            let label = text_runs(&btn["buttonText"]);
                            if !label.is_empty() {
                                shelf.items.push(BrowseCard {
                                    title: label,
                                    subtitle: "Mood & Genre".to_string(),
                                    browse_id: None,
                                    video_id: None,
                                    playlist_id: None,
                                    thumbnail_url: None,
                                    page_type: Some("MOOD_CHIP".to_string()),
                                    explicit: false,
                                });
                            }
                        }
                    }
                }
                if !shelf.items.is_empty() || !shelf.songs.is_empty() {
                    page.shelves.push(shelf);
                }
            } else if let Some(ms) = sec.get("musicShelfRenderer") {
                let mut shelf = HomeShelf {
                    title: text_runs(&ms["title"]),
                    ..Default::default()
                };
                if let Some(items) = ms["contents"].as_array() {
                    for item in items {
                        if let Some(resp) = item.get("musicResponsiveListItemRenderer")
                            && let Some(t) = parse_responsive_track(resp)
                        {
                            shelf.songs.push(t);
                        }
                    }
                }
                if !shelf.songs.is_empty() {
                    page.shelves.push(shelf);
                }
            }
        }
    }
    page.continuation = content["continuations"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|c| c["nextContinuationData"]["continuation"].as_str())
        .map(|s| s.to_string());
    page
}

fn parse_multi_row_track(mr: &Value) -> Option<Track> {
    let title = text_runs(&mr["title"]);
    if title.is_empty() {
        return None;
    }
    let video_id = mr["onTap"]["watchEndpoint"]["videoId"]
        .as_str()
        .or_else(|| {
            mr["overlay"]["musicItemThumbnailOverlayRenderer"]["content"]["musicPlayButtonRenderer"]
                ["playNavigationEndpoint"]["watchEndpoint"]["videoId"]
                .as_str()
        })?
        .to_string();
    let artist = {
        let s = text_runs(&mr["secondTitle"]);
        if !s.is_empty() {
            s
        } else {
            text_runs(&mr["subtitle"])
        }
    };
    let artists = if artist.is_empty() {
        Vec::new()
    } else {
        vec![ArtistRef {
            name: artist,
            browse_id: None,
        }]
    };
    Some(Track {
        video_id,
        title,
        artists,
        album: None,
        duration_ms: None,
        thumbnail_url: best_thumbnail(&mr["thumbnail"]),
        kind: TrackKind::PodcastEpisode,
        explicit: false,
        like_status: LikeStatus::Indifferent,
        set_video_id: None,
        counterpart_video_id: None,
        playlist_id: None,
        added_by: None,
        views_text: None,
        local_path: None,
        audio_only: false,
    })
}

fn parse_two_row_card(two: &Value) -> BrowseCard {
    let nav = &two["navigationEndpoint"];
    let browse_id = nav["browseEndpoint"]["browseId"].as_str().map(str::to_string);
    let page_type = nav["browseEndpoint"]["browseEndpointContextSupportedConfigs"]
        ["browseEndpointContextMusicConfig"]["pageType"]
        .as_str()
        .map(str::to_string);
    let video_id = nav["watchEndpoint"]["videoId"].as_str().map(str::to_string);
    let playlist_id = nav["watchEndpoint"]["playlistId"]
        .as_str()
        .or_else(|| {
            two["thumbnailOverlay"]["musicItemThumbnailOverlayRenderer"]["content"]
                ["musicPlayButtonRenderer"]["playNavigationEndpoint"]["watchPlaylistEndpoint"]
                ["playlistId"]
                .as_str()
        })
        .map(str::to_string);
    BrowseCard {
        title: text_runs(&two["title"]),
        subtitle: text_runs(&two["subtitle"]),
        browse_id,
        video_id,
        playlist_id,
        thumbnail_url: best_thumbnail(&two["thumbnailRenderer"]),
        page_type,
        explicit: two["subtitleBadges"].as_array().map(|b| !b.is_empty()).unwrap_or(false),
    }
}

fn parse_responsive_track(resp: &Value) -> Option<Track> {
    let cols = resp["flexColumns"].as_array()?;
    let title = cols
        .first()
        .map(|c| text_runs(&c["musicResponsiveListItemFlexColumnRenderer"]["text"]))
        .unwrap_or_default();
    let video_id = resp["playlistItemData"]["videoId"]
        .as_str()
        .or_else(|| {
            resp["overlay"]["musicItemThumbnailOverlayRenderer"]["content"]["musicPlayButtonRenderer"]
                ["playNavigationEndpoint"]["watchEndpoint"]["videoId"]
                .as_str()
        })
        .or_else(|| {
            cols.first()
                .and_then(|c| {
                    c["musicResponsiveListItemFlexColumnRenderer"]["text"]["runs"]
                        .as_array()?
                        .first()?["navigationEndpoint"]["watchEndpoint"]["videoId"]
                        .as_str()
                })
        })?
        .to_string();

    let mut artists = Vec::new();
    let mut album = None;
    if let Some(sec) = cols.get(1)
        && let Some(runs) = sec["musicResponsiveListItemFlexColumnRenderer"]["text"]["runs"].as_array()
    {
        for r in runs {
            let name = r["text"].as_str().unwrap_or("").trim();
            if name.is_empty() || name == "•" || name == "&" || name == "," {
                continue;
            }
            let bid = r["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str();
            let pt = r["navigationEndpoint"]["browseEndpoint"]
                ["browseEndpointContextSupportedConfigs"]["browseEndpointContextMusicConfig"]
                ["pageType"]
                .as_str();
            if pt == Some("MUSIC_PAGE_TYPE_ALBUM") {
                album = Some(AlbumRef {
                    name: name.to_string(),
                    browse_id: bid.map(str::to_string),
                });
            } else if pt == Some("MUSIC_PAGE_TYPE_ARTIST") || bid.is_some() {
                artists.push(ArtistRef {
                    name: name.to_string(),
                    browse_id: bid.map(str::to_string),
                });
            } else if artists.is_empty() && !name.contains(':') {
                artists.push(ArtistRef {
                    name: name.to_string(),
                    browse_id: None,
                });
            }
        }
    }

    let duration_ms = resp["fixedColumns"]
        .as_array()
        .and_then(|f| f.first())
        .map(|c| text_runs(&c["musicResponsiveListItemFixedColumnRenderer"]["text"]))
        .and_then(|d| parse_duration_ms(&d));

    let like_status = match resp["menu"]["menuRenderer"]["topLevelButtons"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|b| b["likeButtonRenderer"]["likeStatus"].as_str())
    {
        Some("LIKE") => LikeStatus::Like,
        Some("DISLIKE") => LikeStatus::Dislike,
        _ => LikeStatus::Indifferent,
    };

    Some(Track {
        video_id,
        title,
        artists,
        album,
        duration_ms,
        thumbnail_url: best_thumbnail(&resp["thumbnail"]),
        kind: TrackKind::Song,
        explicit: resp["badges"].as_array().map(|b| !b.is_empty()).unwrap_or(false),
        like_status,
        set_video_id: resp["playlistItemData"]["playlistSetVideoId"]
            .as_str()
            .map(str::to_string),
        ..Default::default()
    })
}

pub fn parse_duration_ms(s: &str) -> Option<u64> {
    let parts: Vec<u64> = s
        .trim()
        .split(':')
        .map(|p| p.parse::<u64>().ok())
        .collect::<Option<Vec<_>>>()?;
    let secs = match parts.as_slice() {
        [m, sec] => m * 60 + sec,
        [h, m, sec] => h * 3600 + m * 60 + sec,
        _ => return None,
    };
    Some(secs * 1000)
}

fn classify_search_responsive(resp: &Value, shelf_title: &str, out: &mut SearchResults) {
    let cols = resp["flexColumns"].as_array();
    let sub_lower = cols
        .and_then(|c| c.get(1))
        .map(|c| text_runs(&c["musicResponsiveListItemFlexColumnRenderer"]["text"]))
        .unwrap_or_default()
        .to_ascii_lowercase();
    let pt_lower = resp["navigationEndpoint"]["browseEndpoint"]
        ["browseEndpointContextSupportedConfigs"]["browseEndpointContextMusicConfig"]["pageType"]
        .as_str()
        .unwrap_or("")
        .to_ascii_lowercase();
    let has_watch = resp["overlay"]["musicItemThumbnailOverlayRenderer"]["content"]
        ["musicPlayButtonRenderer"]["playNavigationEndpoint"]["watchEndpoint"]["videoId"]
        .as_str()
        .is_some()
        || resp["playlistItemData"]["videoId"].as_str().is_some();

    let is_shelf_media =
        shelf_title.contains("song") || shelf_title.contains("video") || shelf_title.contains("episode");
    let is_item_media = has_watch
        && (sub_lower.starts_with("song")
            || sub_lower.starts_with("video")
            || sub_lower.starts_with("episode")
            || sub_lower.starts_with("single")
            || resp["navigationEndpoint"]["browseEndpoint"]["browseId"].is_null());

    if is_shelf_media || is_item_media {
        if let Some(mut t) = parse_responsive_track(resp) {
            if shelf_title.contains("video") || sub_lower.starts_with("video") {
                t.kind = TrackKind::Video;
                out.videos.push(t);
            } else if shelf_title.contains("episode") || sub_lower.starts_with("episode") {
                t.kind = TrackKind::PodcastEpisode;
                out.episodes.push(t);
            } else {
                out.songs.push(t);
            }
            return;
        }
    }

    let card = parse_responsive_card(resp);
    if shelf_title.contains("album")
        || pt_lower.contains("album")
        || sub_lower.starts_with("album")
        || sub_lower.starts_with("single")
        || sub_lower.starts_with("ep •")
    {
        out.albums.push(card);
    } else if shelf_title.contains("artist")
        || pt_lower.contains("artist")
        || sub_lower.starts_with("artist")
    {
        out.artists.push(card);
    } else if shelf_title.contains("community") {
        out.community_playlists.push(card);
    } else if shelf_title.contains("podcast") || sub_lower.starts_with("podcast") {
        out.podcasts.push(card);
    } else {
        out.playlists.push(card);
    }
}

pub fn parse_search_results(query: &str, raw: &Value) -> SearchResults {
    let mut out = SearchResults {
        query: query.to_string(),
        ..Default::default()
    };
    let Some(tabs) = raw["contents"]["tabbedSearchResultsRenderer"]["tabs"].as_array() else {
        return out;
    };
    let Some(sections) = tabs
        .first()
        .and_then(|t| t["tabRenderer"]["content"]["sectionListRenderer"]["contents"].as_array())
    else {
        return out;
    };
    for sec in sections {
        if let Some(card) = sec.get("musicCardShelfRenderer") {
            let title = text_runs(&card["title"]);
            let subtitle = text_runs(&card["subtitle"]);
            let nav = &card["onTap"];
            out.top_result = Some(BrowseCard {
                title: title.clone(),
                subtitle: subtitle.clone(),
                browse_id: nav["browseEndpoint"]["browseId"].as_str().map(str::to_string),
                video_id: nav["watchEndpoint"]["videoId"].as_str().map(str::to_string),
                playlist_id: nav["watchEndpoint"]["playlistId"].as_str().map(str::to_string),
                thumbnail_url: best_thumbnail(&card["thumbnail"]),
                page_type: nav["browseEndpoint"]["browseEndpointContextSupportedConfigs"]
                    ["browseEndpointContextMusicConfig"]["pageType"]
                    .as_str()
                    .map(str::to_string),
                explicit: false,
            });
            if let Some(items) = card["contents"].as_array() {
                for item in items {
                    if let Some(resp) = item.get("musicResponsiveListItemRenderer") {
                        classify_search_responsive(resp, "", &mut out);
                    }
                }
            }
        } else if let Some(shelf) = sec.get("musicShelfRenderer") {
            let title = text_runs(&shelf["title"]).to_ascii_lowercase();
            if let Some(items) = shelf["contents"].as_array() {
                for item in items {
                    if let Some(resp) = item.get("musicResponsiveListItemRenderer") {
                        classify_search_responsive(resp, &title, &mut out);
                    }
                }
            }
        } else if let Some(isec) = sec.get("itemSectionRenderer")
            && let Some(items) = isec["contents"].as_array()
        {
            for item in items {
                if let Some(shelf) = item.get("musicShelfRenderer") {
                    let title = text_runs(&shelf["title"]).to_ascii_lowercase();
                    if let Some(sitems) = shelf["contents"].as_array() {
                        for sit in sitems {
                            if let Some(resp) = sit.get("musicResponsiveListItemRenderer") {
                                classify_search_responsive(resp, &title, &mut out);
                            }
                        }
                    }
                } else if let Some(resp) = item.get("musicResponsiveListItemRenderer") {
                    classify_search_responsive(resp, "", &mut out);
                }
            }
        }
    }
    out
}

fn parse_responsive_card(resp: &Value) -> BrowseCard {
    let cols = resp["flexColumns"].as_array();
    let title = cols
        .and_then(|c| c.first())
        .map(|c| text_runs(&c["musicResponsiveListItemFlexColumnRenderer"]["text"]))
        .unwrap_or_default();
    let subtitle = cols
        .and_then(|c| c.get(1))
        .map(|c| text_runs(&c["musicResponsiveListItemFlexColumnRenderer"]["text"]))
        .unwrap_or_default();
    BrowseCard {
        title,
        subtitle,
        browse_id: resp["navigationEndpoint"]["browseEndpoint"]["browseId"]
            .as_str()
            .map(str::to_string),
        video_id: None,
        playlist_id: None,
        thumbnail_url: best_thumbnail(&resp["thumbnail"]),
        page_type: resp["navigationEndpoint"]["browseEndpoint"]
            ["browseEndpointContextSupportedConfigs"]["browseEndpointContextMusicConfig"]
            ["pageType"]
            .as_str()
            .map(str::to_string),
        explicit: false,
    }
}

fn parse_collection_page(browse_id: &str, raw: &Value) -> CollectionPage {
    let mut page = CollectionPage {
        browse_id: browse_id.to_string(),
        is_liked_playlist: browse_id == "VLLM" || browse_id == "FEmusic_liked_videos",
        ..Default::default()
    };
    let two_col = &raw["contents"]["twoColumnBrowseResultsRenderer"];
    let header = two_col["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"][0]
        .get("musicResponsiveHeaderRenderer")
        .or_else(|| two_col["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"][0].get("musicEditablePlaylistDetailHeaderRenderer").map(|e| &e["header"]["musicResponsiveHeaderRenderer"]))
        .or_else(|| raw["header"].get("musicDetailHeaderRenderer"));
    if let Some(h) = header {
        page.title = text_runs(&h["title"]);
        page.subtitle = text_runs(&h["subtitle"]);
        let desc = text_runs(&h["description"]["musicDescriptionShelfRenderer"]["description"]);
        if !desc.is_empty() {
            page.description = Some(desc);
        }
        page.thumbnail_url = best_thumbnail(&h["thumbnail"]);
    }
    if let Some(secs) = two_col["secondaryContents"]["sectionListRenderer"]["contents"].as_array() {
        for sec in secs {
            if let Some(shelf) = sec
                .get("musicPlaylistShelfRenderer")
                .or_else(|| sec.get("musicShelfRenderer"))
            {
                if let Some(pid) = shelf["playlistId"].as_str() {
                    page.playlist_id = Some(pid.to_string());
                }
                if let Some(items) = shelf["contents"].as_array() {
                    for item in items {
                        if let Some(resp) = item.get("musicResponsiveListItemRenderer")
                            && let Some(t) = parse_responsive_track(resp)
                        {
                            page.tracks.push(t);
                        }
                    }
                }
            }
        }
    }
    page
}

fn parse_artist_page(browse_id: &str, raw: &Value) -> ArtistPage {
    let mut page = ArtistPage {
        browse_id: browse_id.to_string(),
        ..Default::default()
    };
    let h = &raw["header"]["musicImmersiveHeaderRenderer"];
    if !h.is_null() {
        page.name = text_runs(&h["title"]);
        let d = text_runs(&h["description"]);
        if !d.is_empty() {
            page.description = Some(d);
        }
        page.thumbnail_url = best_thumbnail(&h["thumbnail"]);
        page.monthly_listeners = Some(text_runs(&h["monthlyListenerCount"])).filter(|s| !s.is_empty());
        page.subscribed = h["subscriptionButton"]["subscribeButtonRenderer"]["subscribed"]
            .as_bool()
            .unwrap_or(false);
        page.channel_id = h["subscriptionButton"]["subscribeButtonRenderer"]["channelId"]
            .as_str()
            .map(str::to_string);
    }
    let home_parsed = parse_home_page(raw);
    for sh in home_parsed.shelves {
        if !sh.songs.is_empty() && page.top_songs.is_empty() {
            page.top_songs = sh.songs;
        } else {
            page.shelves.push(sh);
        }
    }
    page
}

fn collect_watch_next_tracks(v: &Value, out: &mut Vec<Track>) {
    match v {
        Value::Object(map) => {
            if let Some(r) = map.get("playlistPanelVideoRenderer")
                && let Some(vid) = r["videoId"].as_str()
            {
                let title = text_runs(&r["title"]);
                let artist_text = text_runs(&r["longBylineText"]);
                let duration_ms = parse_duration_ms(&text_runs(&r["lengthText"]));
                out.push(Track {
                    video_id: vid.to_string(),
                    title,
                    artists: if artist_text.is_empty() {
                        Vec::new()
                    } else {
                        vec![ArtistRef {
                            name: artist_text,
                            browse_id: None,
                        }]
                    },
                    duration_ms,
                    thumbnail_url: best_thumbnail(&r["thumbnail"]),
                    ..Default::default()
                });
            }
            for child in map.values() {
                collect_watch_next_tracks(child, out);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_watch_next_tracks(item, out);
            }
        }
        _ => {}
    }
}

fn collect_search_suggestions(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(map) => {
            if let Some(r) = map.get("searchSuggestionRenderer") {
                let txt = text_runs(&r["suggestion"]);
                if !txt.is_empty() {
                    out.push(txt);
                }
            } else if let Some(r) = map.get("historySuggestionRenderer") {
                let txt = text_runs(&r["suggestion"]);
                if !txt.is_empty() {
                    out.push(txt);
                }
            }
            for child in map.values() {
                collect_search_suggestions(child, out);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_search_suggestions(item, out);
            }
        }
        _ => {}
    }
}

fn extract_account_info(v: &Value, state: &mut AccountState) {
    match v {
        Value::Object(map) => {
            if let Some(hdr) = map.get("activeAccountHeaderRenderer") {
                let name = text_runs(&hdr["accountName"]);
                if !name.is_empty() {
                    state.account_name = Some(name);
                }
                state.avatar_url = best_thumbnail(&hdr["accountPhoto"]);
            }
            for child in map.values() {
                extract_account_info(child, state);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                extract_account_info(item, state);
            }
        }
        _ => {}
    }
}

fn collect_channels(v: &Value, out: &mut Vec<ChannelInfo>) {
    match v {
        Value::Object(map) => {
            if let Some(acc) = map.get("accountItemRenderer") {
                let name = text_runs(&acc["accountName"]);
                let handle = text_runs(&acc["channelHandle"]);
                let page_id = acc["serviceEndpoint"]["selectActiveIdentityEndpoint"]
                    ["supportedTokens"]
                    .as_array()
                    .and_then(|arr| {
                        arr.iter()
                            .find_map(|t| t["pageIdToken"]["pageId"].as_str())
                    })
                    .map(str::to_string);
                out.push(ChannelInfo {
                    name,
                    handle: if handle.is_empty() { None } else { Some(handle) },
                    page_id,
                    avatar_url: best_thumbnail(&acc["accountPhoto"]),
                    selected: acc["isSelected"].as_bool().unwrap_or(false),
                });
            }
            for child in map.values() {
                collect_channels(child, out);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_channels(item, out);
            }
        }
        _ => {}
    }
}

fn collect_comments(v: &Value, out: &mut Vec<SongComment>) {
    match v {
        Value::Object(map) => {
            if let Some(c) = map.get("commentEntityPayload") {
                let id = c["properties"]["commentId"]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                let text = c["properties"]["content"]["content"]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                let author = c["author"]["displayName"].as_str().unwrap_or("").to_string();
                let author_thumb = c["author"]["avatarThumbnailUrl"]
                    .as_str()
                    .map(str::to_string);
                let published_text = c["properties"]["publishedTime"]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                let likes_text = c["toolbar"]["likeCountLiked"]
                    .as_str()
                    .or_else(|| c["toolbar"]["likeCountNotliked"].as_str())
                    .unwrap_or("0")
                    .to_string();
                if !id.is_empty() {
                    out.push(SongComment {
                        id,
                        author,
                        author_thumb,
                        text,
                        published_text,
                        likes_text,
                        is_liked: false,
                        reply_count: c["properties"]["replyLevel"].as_u64().unwrap_or(0) as u32,
                        reply_continuation: None,
                        replies: Vec::new(),
                    });
                }
            }
            for child in map.values() {
                collect_comments(child, out);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_comments(item, out);
            }
        }
        _ => {}
    }
}

fn find_first_string_key(v: &Value, target_key: &str) -> Option<String> {
    match v {
        Value::Object(map) => {
            if let Some(val) = map.get(target_key).and_then(|x| x.as_str()) {
                return Some(val.to_string());
            }
            for child in map.values() {
                if let Some(found) = find_first_string_key(child, target_key) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => {
            for item in arr {
                if let Some(found) = find_first_string_key(item, target_key) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}
