use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

pub const BUILTIN_THEMES_JSON: &str = include_str!("../../../assets/themes/themes.json");

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub creators: Vec<String>,
    pub blurb: String,
    pub source: String,
    pub accent: Option<String>,
    pub background: ThemeBackground,
    pub lyrics: ThemeLyrics,
    pub cover: ThemeCover,
    pub now_playing: ThemeNowPlaying,
    pub chrome: ThemeChrome,
    pub app: ThemeApp,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThemeBackground {
    pub mode: Option<String>,
    pub solid: Option<String>,
    pub solid_light: Option<String>,
    pub intensity: Option<f32>,
    pub saturation: Option<f32>,
    pub scale: Option<f32>,
    pub speed: Option<f32>,
    pub audio_speed: Option<f32>,
    pub reactive: Option<f32>,
    pub beat_threshold: Option<f32>,
    pub np_dim: Option<f32>,
    pub np_contrast: Option<f32>,
    pub page_dim: Option<f32>,
    pub auto_dim: Option<f32>,
    pub auto_dim_from: Option<f32>,
    pub dither: Option<f32>,
    pub blur_passes: Option<u32>,
    pub crossfade_delay: Option<f32>,
    pub crossfade_secs: Option<f32>,
    pub fade: Option<Vec<serde_json::Value>>,
    pub scrim: Option<f32>,
    pub scrim_across: Option<bool>,
    pub scrim_gradient: Option<Vec<serde_json::Value>>,
    pub fullbleed_fade: Option<bool>,
    pub fullscreen_fullbleed: Option<i32>,
    pub video_backdrop: Option<bool>,
    pub overlays: Option<Vec<serde_json::Value>>,
    pub layer: Option<ThemeBgLayer>,
    pub video: Option<ThemeBgVideo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThemeBgLayer {
    pub brightness: Option<f32>,
    pub opacity: Option<f32>,
    pub pulse: Option<f32>,
    pub pulse_secs: Option<f32>,
    pub rotate_secs: Option<f32>,
    pub saturate: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThemeBgVideo {
    pub auto_dim: Option<f32>,
    pub blur_passes: Option<u32>,
    pub dither: Option<f32>,
    pub saturation: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThemeTransition {
    pub delay: Option<f32>,
    pub frac: Option<f32>,
    pub secs: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThemeWordBounce {
    pub dur_ratio: Option<f32>,
    pub from_alpha: Option<f32>,
    pub lift: Option<f32>,
    pub scale: Option<f32>,
    pub secs: Option<f32>,
    pub settle: Option<f32>,
    pub side_em: Option<f32>,
    pub spring: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThemeLetterWave {
    pub on: Option<bool>,
    pub crest: Option<f32>,
    pub emphasis: Option<f32>,
    pub glow_rem: Option<f32>,
    pub long_secs: Option<f32>,
    pub max_letters: Option<u32>,
    pub min_secs: Option<f32>,
    pub rest_scale: Option<f32>,
    pub secs: Option<f32>,
    pub settle: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThemeLyrics {
    pub font: Option<String>,
    pub weight: Option<String>,
    pub background_weight: Option<String>,
    pub credits_weight: Option<String>,
    pub rem: Option<f32>,
    pub font_rem: Option<Vec<[f32; 2]>>,
    pub font_vw: Option<Vec<serde_json::Value>>,
    pub font_vw_full: Option<Vec<serde_json::Value>>,
    pub font_vw_steps: Option<Vec<serde_json::Value>>,
    pub fullscreen_scale: Option<f32>,
    pub fullscreen_padding_rem: Option<f32>,
    pub fullscreen_inline: Option<Vec<f32>>,
    pub line_height: Option<f32>,
    pub letter_spacing_em: Option<f32>,
    pub padding_inline: Option<Vec<f32>>,
    pub padding_top: Option<f32>,
    pub padding_vw: Option<Vec<f32>>,
    pub line_padding_rem: Option<f32>,
    pub line_padding_vh: Option<Vec<f32>>,
    pub anchor: Option<f32>,
    pub agent_align: Option<String>,
    pub agent_colors: Option<Vec<String>>,
    pub agent_glow: Option<Vec<serde_json::Value>>,
    pub dim_alpha: Option<f32>,
    pub dim_from_agent: Option<bool>,
    pub active_alpha: Option<f32>,
    pub active_scale: Option<f32>,
    pub active_blur_from: Option<f32>,
    pub active_opacity_line_synced: Option<f32>,
    pub active_glow: Option<Vec<serde_json::Value>>,
    pub active_glow_colors: Option<Vec<String>>,
    pub past: Option<Vec<[f32; 2]>>,
    pub past_color: Option<String>,
    pub past_dim_alpha: Option<f32>,
    pub past_line_synced: Option<Vec<[f32; 2]>>,
    pub upcoming: Option<Vec<[f32; 2]>>,
    pub upcoming_line_synced: Option<Vec<[f32; 2]>>,
    pub opacity_transition: Option<ThemeTransition>,
    pub blur_transition: Option<ThemeTransition>,
    pub past_opacity_transition: Option<ThemeTransition>,
    pub past_blur_transition: Option<ThemeTransition>,
    pub active_opacity_transition: Option<ThemeTransition>,
    pub active_blur_transition: Option<ThemeTransition>,
    pub scroll_transition: Option<ThemeTransition>,
    pub scroll_opacity_transition: Option<ThemeTransition>,
    pub wobble: Option<bool>,
    pub wobble_secs: Option<f32>,
    pub letter_wave: Option<ThemeLetterWave>,
    pub word_bounce: Option<ThemeWordBounce>,
    pub word_rise_px: Option<f32>,
    pub word_rise_secs: Option<f32>,
    pub word_rise_ratio: Option<f32>,
    pub word_gap_em: Option<f32>,
    pub word_rest_em: Option<f32>,
    pub word_rest_scale: Option<f32>,
    pub word_shadow: Option<Vec<serde_json::Value>>,
    pub word_shadow_blur: Option<f32>,
    pub word_shadow_unsung: Option<bool>,
    pub glow_alpha: Option<f32>,
    pub long_glow_alpha: Option<f32>,
    pub glow_color: Option<String>,
    pub glow_ease: Option<Vec<f32>>,
    pub glow_fade_secs: Option<f32>,
    pub glow_min_secs: Option<f32>,
    pub glow_ratio: Option<f32>,
    pub glow_rem: Option<f32>,
    pub aura: Option<Vec<serde_json::Value>>,
    pub aura_colors: Option<Vec<String>>,
    pub background_alpha: Option<f32>,
    pub background_em: Option<f32>,
    pub background_gap_em: Option<f32>,
    pub background_lit_alpha: Option<f32>,
    pub background_sung_alpha: Option<f32>,
    pub balance: Option<bool>,
    pub scroll_secs: Option<f32>,
    pub scroll_offset: Option<f32>,
    pub scroll_opacity: Option<f32>,
    pub scroll_scale: Option<f32>,
    pub scroll_curve: Option<Vec<f32>>,
    pub scroll_ease: Option<Vec<f32>>,
    pub early_scroll: Option<f32>,
    pub line_ease: Option<Vec<f32>>,
    pub line_enter: Option<Vec<serde_json::Value>>,
    pub line_exit: Option<Vec<serde_json::Value>>,
    pub line_exit_by_side: Option<bool>,
    pub line_fade_secs: Option<f32>,
    pub line_stagger: Option<f32>,
    pub scale_ease: Option<Vec<f32>>,
    pub scale_exit_ease: Option<Vec<f32>>,
    pub scale_secs: Option<f32>,
    pub pre_sharp_secs: Option<f32>,
    pub rest_scale: Option<f32>,
    pub rest_saturate: Option<f32>,
    pub rest_saturate_far: Option<f32>,
    pub fill: Option<String>,
    pub sung_color: Option<String>,
    pub sung_fade: Option<Vec<f32>>,
    pub sweep_band: Option<Vec<serde_json::Value>>,
    pub sweep_band_width: Option<f32>,
    pub sweep_end: Option<Vec<serde_json::Value>>,
    pub sweep_lead: Option<f32>,
    pub sweep_ratio: Option<f32>,
    pub sweep_soft: Option<f32>,
    pub stroke_color: Option<String>,
    pub stroke_em: Option<f32>,
    pub edge_fade: Option<Vec<f32>>,
    pub exit_fade: Option<Vec<f32>>,
    pub hover_box: Option<Vec<serde_json::Value>>,
    pub hover_box_line: Option<f32>,
    pub hover_box_pop: Option<Vec<serde_json::Value>>,
    pub hover_dim_alpha: Option<f32>,
    pub hover_glow: Option<Vec<serde_json::Value>>,
    pub hover_glow_sung_only: Option<bool>,
    pub hover_opacity: Option<f32>,
    pub hover_reveal: Option<bool>,
    pub hover_scale: Option<f32>,
    pub hover_unsung_alpha: Option<f32>,
    pub instrumental: Option<String>,
    pub instrumental_breathe: Option<Vec<f32>>,
    pub instrumental_chip: Option<f32>,
    pub instrumental_glow: Option<f32>,
    pub instrumental_rem: Option<f32>,
    pub hide_instrumental_only: Option<bool>,
    pub dot_em: Option<Vec<f32>>,
    pub ring_wave: Option<bool>,
    pub panel_reveal: Option<bool>,
    pub reveal_dim_alpha: Option<f32>,
    pub marker_colors: Option<Vec<String>>,
    pub marker_colors_alt: Option<Vec<String>>,
    pub marker_hover: Option<f32>,
    pub marker_px: Option<Vec<f32>>,
    pub credits_alpha: Option<Vec<f32>>,
    pub credits_center: Option<bool>,
    pub credits_margin_rem: Option<f32>,
    pub column_overlays: Option<Vec<serde_json::Value>>,
    pub resume_black: Option<bool>,
    pub resume_fullscreen: Option<Vec<serde_json::Value>>,
    pub resume_height: Option<f32>,
    pub resume_look: Option<Vec<serde_json::Value>>,
    pub resume_shadow: Option<Vec<serde_json::Value>>,
    pub resume_text_px: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThemeCover {
    pub radius: Option<f32>,
    pub radius_pct: Option<f32>,
    pub shape: Option<String>,
    pub size: Option<f32>,
    pub size_vh: Option<f32>,
    pub size_steps: Option<Vec<serde_json::Value>>,
    pub max_frac: Option<f32>,
    pub max_px: Option<f32>,
    pub brightness: Option<f32>,
    pub opacity: Option<f32>,
    pub hover_dim: Option<f32>,
    pub spin_secs: Option<f32>,
    pub spin_when_paused: Option<bool>,
    pub disc_slide_secs: Option<f32>,
    pub record_details: Option<bool>,
    pub open_fade: Option<bool>,
    pub open_scale: Option<f32>,
    pub open_secs: Option<f32>,
    pub open_slide: Option<f32>,
    pub offset_vh: Option<Vec<f32>>,
    pub padding: Option<Vec<f32>>,
    pub outline: Option<Vec<f32>>,
    pub overlay_gradient: Option<Vec<serde_json::Value>>,
    pub shadow: Option<f32>,
    pub shadow_blur: Option<f32>,
    pub shadow_offset: Option<f32>,
    pub shadow2: Option<Vec<f32>>,
    pub shadow3: Option<Vec<f32>>,
    pub shadow4: Option<Vec<f32>>,
    pub shadow5: Option<Vec<f32>>,
    pub fullscreen: Option<ThemeCoverFullscreen>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThemeCoverFullscreen {
    pub top_only: Option<bool>,
    pub max_px: Option<f32>,
    pub brightness: Option<f32>,
    pub corner_layout: Option<bool>,
    pub layout: Option<String>,
    pub side: Option<String>,
    pub size_vh: Option<f32>,
    pub width_frac: Option<f32>,
    pub radius: Option<f32>,
    pub radius_pct: Option<f32>,
    pub plain_shape: Option<bool>,
    pub no_outline: Option<bool>,
    pub padding: Option<Vec<f32>>,
    pub shadow: Option<f32>,
    pub enter: Option<Vec<serde_json::Value>>,
    pub leave: Option<Vec<serde_json::Value>>,
    pub enter_shift_vh: Option<f32>,
    pub leave_shift_vh: Option<f32>,
    pub settle_fade: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThemeNowPlaying {
    pub panel_frac: Option<Vec<f32>>,
    pub title_align: Option<String>,
    pub title_px: Option<f32>,
    pub title_max_px: Option<f32>,
    pub title_alpha: Option<f32>,
    pub title_weight: Option<String>,
    pub title_lyric_font: Option<bool>,
    pub title_edge_fade: Option<f32>,
    pub title_shadow: Option<Vec<f32>>,
    pub artist_alpha: Option<f32>,
    pub artist_px: Option<f32>,
    pub artist_weight: Option<String>,
    pub show_title: Option<bool>,
    pub show_video_switch: Option<bool>,
    pub header_autohide: Option<bool>,
    pub cover_controls: Option<bool>,
    pub cover_buttons: Option<Vec<serde_json::Value>>,
    pub cover_play_bare: Option<bool>,
    pub cover_play_hover: Option<f32>,
    pub cover_play_px: Option<f32>,
    pub cover_progress: Option<bool>,
    pub video_lyrics: Option<bool>,
    pub video_max_frac: Option<f32>,
    pub video_panel_frac: Option<Vec<f32>>,
    pub video_pill: Option<bool>,
    pub video_radius: Option<f32>,
    pub fullscreen_cover_buttons: Option<Vec<serde_json::Value>>,
    pub fullscreen_padding: Option<Vec<f32>>,
    pub fullscreen_panel_frac: Option<f32>,
    pub fullscreen_panel_inset: Option<Vec<f32>>,
    pub fullscreen_progress_px: Option<f32>,
    pub fullscreen_progress_radius: Option<f32>,
    pub fullscreen_show_title: Option<bool>,
    pub fullscreen_text_px: Option<Vec<f32>>,
    pub fullscreen_title_weight: Option<String>,
    pub fullscreen_title_card: Option<ThemeTitleCard>,
    pub info_card: Option<bool>,
    pub info_card_fullscreen_only: Option<bool>,
    pub info_card_look: Option<Vec<serde_json::Value>>,
    pub info_card_margin: Option<f32>,
    pub info_card_text_only: Option<bool>,
    pub info_card_top: Option<bool>,
    pub info_card_weights: Option<Vec<String>>,
    pub no_lyrics_text: Option<String>,
    pub no_lyrics: Option<ThemeNoLyrics>,
    pub switch: Option<ThemeNpSwitch>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThemeTitleCard {
    pub fill: Option<f32>,
    pub stroke: Option<f32>,
    pub radius: Option<f32>,
    pub shadow: Option<Vec<f32>>,
    pub attached: Option<bool>,
    pub dashed: Option<bool>,
    pub pad: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThemeNoLyrics {
    pub center_after: Option<f32>,
    pub icon: Option<bool>,
    pub rem: Option<f32>,
    pub stays: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThemeNpSwitch {
    pub at_corner: Option<bool>,
    pub at_right: Option<bool>,
    pub back: Option<f32>,
    pub back_black: Option<bool>,
    pub plain: Option<bool>,
    pub radius: Option<f32>,
    pub selected: Option<f32>,
    pub shadow: Option<Vec<f32>>,
    pub stroke: Option<f32>,
    pub y_offset_full: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThemeChrome {
    pub radius: Option<f32>,
    pub player_bar: Option<String>,
    pub bar_height: Option<f32>,
    pub bar_radius: Option<f32>,
    pub bar_color: Option<String>,
    pub bar_margin: Option<Vec<f32>>,
    pub bar_max_px: Option<f32>,
    pub bar_pad: Option<Vec<f32>>,
    pub bar_border_alpha: Option<f32>,
    pub bar_byline_alpha: Option<f32>,
    pub bar_byline_px: Option<f32>,
    pub bar_cover_alpha: Option<f32>,
    pub bar_docked_shadow: Option<Vec<f32>>,
    pub bar_edge_color: Option<String>,
    pub bar_edge_top: Option<bool>,
    pub bar_layout: Option<String>,
    pub bar_np_alpha: Option<f32>,
    pub bar_np_border: Option<bool>,
    pub bar_np_no_edge: Option<bool>,
    pub bar_shadow: Option<Vec<f32>>,
    pub bar_tint: Option<Vec<serde_json::Value>>,
    pub bar_tint_alpha: Option<f32>,
    pub bar_title_px: Option<f32>,
    pub bar_title_weight: Option<String>,
    pub byline_marquee: Option<bool>,
    pub disc_secs: Option<f32>,
    pub hide_volume: Option<bool>,
    pub icon_alpha: Option<f32>,
    pub icon_scale: Option<f32>,
    pub like_hover_scale: Option<f32>,
    pub like_on_hover: Option<bool>,
    pub marquee_fade: Option<f32>,
    pub marquee_secs: Option<f32>,
    pub play_button: Option<String>,
    pub play_scale: Option<f32>,
    pub progress_alpha: Option<f32>,
    pub progress_at: Option<String>,
    pub progress_color: Option<String>,
    pub progress_gradient: Option<Vec<String>>,
    pub progress_inset: Option<f32>,
    pub progress_px: Option<f32>,
    pub progress_radius: Option<f32>,
    pub progress_thumb: Option<bool>,
    pub progress_thumb_color: Option<String>,
    pub progress_thumb_dot: Option<bool>,
    pub progress_thumb_dot_color: Option<String>,
    pub progress_thumb_dot_frac: Option<f32>,
    pub progress_thumb_pill: Option<Vec<f32>>,
    pub progress_thumb_px: Option<f32>,
    pub progress_track: Option<f32>,
    pub progress_width_frac: Option<f32>,
    pub side_alpha: Option<f32>,
    pub thumb_disc_secs: Option<f32>,
    pub thumb_glow: Option<Vec<f32>>,
    pub thumb_glow_color: Option<String>,
    pub thumb_px: Option<f32>,
    pub thumb_radius: Option<f32>,
    pub time_alpha: Option<f32>,
    pub time_at: Option<String>,
    pub time_weight: Option<String>,
    pub tip_fill: Option<String>,
    pub tip_text: Option<String>,
    pub track_block: Option<Vec<serde_json::Value>>,
    pub transport_gap: Option<f32>,
    pub transport_scale: Option<f32>,
    pub transport_shift: Option<f32>,
    pub transport_shift_frac: Option<f32>,
    pub volume_on_hover: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThemeApp {
    pub font: Option<String>,
    pub page_bg: Option<String>,
    pub sidebar: Option<String>,
    pub sidebar_alpha: Option<f32>,
    pub sidebar_border: Option<f32>,
    pub bar_alpha: Option<f32>,
    pub bar_border: Option<bool>,
    pub nav: Option<String>,
    pub chip: Option<String>,
    pub chip_radius: Option<f32>,
    pub card_radius: Option<f32>,
    pub card_fill: Option<f32>,
    pub card_stroke: Option<f32>,
    pub thumb_radius: Option<f32>,
    pub panel_radius: Option<f32>,
    pub menu_radius: Option<f32>,
    pub menu_border: Option<f32>,
    pub menu_color: Option<String>,
    pub search_radius: Option<f32>,
    pub search_border: Option<f32>,
    pub search_alpha: Option<f32>,
    pub text_color: Option<String>,
    pub text_dim: Option<String>,
    pub accent_controls: Option<bool>,
    pub all_bold: Option<bool>,
    pub squircle: Option<bool>,
    pub hide_scrollbars: Option<bool>,
    pub tabular_digits: Option<bool>,
    pub queue_upper: Option<bool>,
    pub queue_card: Option<bool>,
    pub morph_loader: Option<bool>,
    pub dialog_bottom_line: Option<bool>,
    pub heading_px: Option<f32>,
    pub heading_weight: Option<String>,
    pub heading_tracking_em: Option<f32>,
    pub header_title_px: Option<f32>,
    pub header_title_weight: Option<String>,
    pub header_art_hover: Option<f32>,
    pub header_art_shadow: Option<Vec<f32>>,
    pub header_gradient: Option<Vec<serde_json::Value>>,
    pub header_image_alpha: Option<f32>,
    pub header_play_shadow: Option<Vec<f32>>,
    pub hover: Option<f32>,
    pub immersive_header: Option<f32>,
    pub np_open_secs: Option<f32>,
    pub np_solid: Option<String>,
    pub page_contrast: Option<f32>,
    pub page_dim: Option<f32>,
    pub page_rise_px: Option<f32>,
    pub page_saturation: Option<f32>,
    pub page_scale: Option<f32>,
    pub page_wash: Option<Vec<f32>>,
    pub page_wash_color: Option<String>,
    pub strap_alpha: Option<f32>,
    pub ui_fade_secs: Option<f32>,
    pub top_songs_cols: Option<u32>,
    pub scrollbar: Option<Vec<f32>>,
    pub scrollbar_color: Option<String>,
    pub scrollbar_home_hidden: Option<bool>,
    pub sheet: Option<Vec<serde_json::Value>>,
    pub glass: Option<HashMap<String, Vec<f32>>>,
    pub icons: Option<HashMap<String, ThemeIcon>>,
    pub controls: Option<serde_json::Value>,
    pub nav_item: Option<serde_json::Value>,
    pub chip_look: Option<serde_json::Value>,
    pub card_look: Option<serde_json::Value>,
    pub row_look: Option<serde_json::Value>,
    pub menu_look: Option<serde_json::Value>,
    pub queue_look: Option<serde_json::Value>,
    pub search_look: Option<serde_json::Value>,
    pub toast_look: Option<serde_json::Value>,
    pub toggle_look: Option<serde_json::Value>,
    pub top_bar: Option<serde_json::Value>,
    pub input: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThemeIcon {
    pub view: [f32; 2],
    pub origin: [f32; 2],
    pub d: String,
    pub stroke: Option<f32>,
    pub flip: Option<bool>,
}

static BUILTIN_THEMES: OnceLock<Vec<Theme>> = OnceLock::new();

pub fn builtin_themes() -> &'static [Theme] {
    BUILTIN_THEMES.get_or_init(|| {
        serde_json::from_str(BUILTIN_THEMES_JSON).expect("embedded themes.json must parse")
    })
}

pub fn find_theme(id: &str) -> &'static Theme {
    let themes = builtin_themes();
    themes
        .iter()
        .find(|t| t.id == id)
        .or_else(|| themes.iter().find(|t| t.id == "ytm-rs"))
        .unwrap_or(&themes[0])
}

pub fn parse_hex_color(hex: &str) -> Option<[u8; 3]> {
    let s = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if s.len() == 6 {
        let r = u8::from_str_radix(&s[0..2], 16).ok()?;
        let g = u8::from_str_radix(&s[2..4], 16).ok()?;
        let b = u8::from_str_radix(&s[4..6], 16).ok()?;
        Some([r, g, b])
    } else {
        None
    }
}

#[derive(Debug, Clone, Default)]
pub struct ThemeConfColors {
    pub accent: Option<[u8; 3]>,
    pub text: Option<[u8; 3]>,
    pub background: Option<[u8; 3]>,
}

/// Parses `theme.conf` or `accent.txt` key=value / hex line formats.
pub fn parse_theme_conf(input: &str) -> ThemeConfColors {
    let mut out = ThemeConfColors::default();
    for raw_line in input.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if let Some((k, v)) = line.split_once('=').or_else(|| line.split_once(':')) {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().trim_matches('"').trim_matches('\'');
            if let Some(rgb) = parse_hex_color(val) {
                match key.as_str() {
                    "accent" | "accent_color" | "accent_colour" | "primary" => out.accent = Some(rgb),
                    "text" | "fg" | "foreground" => out.text = Some(rgb),
                    "background" | "bg" => out.background = Some(rgb),
                    _ => {}
                }
            }
        } else if out.accent.is_none()
            && let Some(rgb) = parse_hex_color(line)
        {
            out.accent = Some(rgb);
        }
    }
    out
}
