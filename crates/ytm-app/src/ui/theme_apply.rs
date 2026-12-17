use egui::{Color32, CornerRadius, Stroke, Visuals};
use ytm_core::settings::{AppearanceMode, Settings};
use ytm_core::theme::{Theme, ThemeConfColors, parse_hex_color};

#[derive(Debug, Clone, Copy)]
pub struct ResolvedPalette {
    pub dark: bool,
    pub page_bg: Color32,
    pub sidebar_bg: Color32,
    pub bar_bg: Color32,
    pub card_bg: Color32,
    pub card_stroke: Color32,
    pub chip_bg: Color32,
    pub surface_grouped: Color32,
    pub surface_elevated: Color32,
    pub glass_bg: Color32,
    pub separator: Color32,
    pub fill_tertiary: Color32,
    pub switch_on: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_tertiary: Color32,
    pub card_radius: f32,
    pub chip_radius: f32,
    pub bar_radius: f32,
    pub bar_height: f32,
}

fn color_from_hex(hex: Option<&str>, fallback: Color32) -> Color32 {
    hex.and_then(parse_hex_color)
        .map(|[r, g, b]| Color32::from_rgb(r, g, b))
        .unwrap_or(fallback)
}

pub fn contrast_on(bg: Color32) -> Color32 {
    let lum = 0.2126 * (bg.r() as f32 / 255.0).powf(2.2)
        + 0.7152 * (bg.g() as f32 / 255.0).powf(2.2)
        + 0.0722 * (bg.b() as f32 / 255.0).powf(2.2);
    if lum > 0.45 {
        Color32::from_rgb(16, 16, 20)
    } else {
        Color32::WHITE
    }
}

pub fn resolve_palette(
    theme: &Theme,
    settings: &Settings,
    theme_conf: Option<&ThemeConfColors>,
    dynamic_accent: Option<[u8; 3]>,
) -> ResolvedPalette {
    let dark = match settings.mode {
        AppearanceMode::Light => false,
        AppearanceMode::Dark | AppearanceMode::System => true,
    };

    let def_page = if dark {
        Color32::from_rgb(14, 14, 18)
    } else {
        Color32::from_rgb(242, 242, 247)
    };
    let def_side = if dark {
        Color32::from_rgba_unmultiplied(20, 20, 24, 240)
    } else {
        Color32::from_rgba_unmultiplied(249, 249, 252, 242)
    };
    let def_bar = if dark {
        Color32::from_rgba_unmultiplied(28, 28, 34, 238)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 242)
    };

    let mut page_bg = color_from_hex(theme.app.page_bg.as_deref(), def_page);
    if !dark && theme.app.page_bg.is_none() {
        page_bg = def_page;
    }
    if settings.flat_bg {
        page_bg = Color32::from_rgb(settings.flat_color[0], settings.flat_color[1], settings.flat_color[2]);
    }
    if settings.accent_source == "file"
        && let Some(tc) = theme_conf
        && let Some([r, g, b]) = tc.background
    {
        page_bg = Color32::from_rgb(r, g, b);
    }

    // Apple Music signature rose-red fallback when theme omits an accent
    let mut accent = color_from_hex(theme.accent.as_deref(), Color32::from_rgb(250, 45, 72));
    match settings.accent_source.as_str() {
        "custom" => {
            accent = Color32::from_rgb(
                settings.custom_accent[0],
                settings.custom_accent[1],
                settings.custom_accent[2],
            );
        }
        "file" => {
            if let Some(tc) = theme_conf
                && let Some([r, g, b]) = tc.accent
            {
                accent = Color32::from_rgb(r, g, b);
            }
        }
        "cover" | "album" => {
            if let Some([r, g, b]) = dynamic_accent {
                accent = Color32::from_rgb(r, g, b);
            }
        }
        _ => {}
    }

    let text = if settings.accent_source == "file"
        && let Some(tc) = theme_conf
        && let Some([r, g, b]) = tc.text
    {
        Color32::from_rgb(r, g, b)
    } else if dark {
        color_from_hex(theme.app.text_color.as_deref(), Color32::WHITE)
    } else {
        Color32::from_rgb(17, 17, 20)
    };

    // Meets >= 7:1 contrast on iOS grouped dark/light surfaces
    let text_dim = color_from_hex(
        theme.app.text_dim.as_deref(),
        if dark {
            Color32::from_rgb(181, 181, 190)
        } else {
            Color32::from_rgb(82, 82, 91)
        },
    );
    let text_tertiary = if dark {
        Color32::from_rgb(138, 138, 148)
    } else {
        Color32::from_rgb(112, 112, 122)
    };

    let sidebar_bg = color_from_hex(theme.app.sidebar.as_deref(), def_side);
    let bar_bg = color_from_hex(theme.chrome.bar_color.as_deref(), def_bar);
    let card_fill_alpha = ((theme.app.card_fill.unwrap_or(0.08).clamp(0.02, 0.45)) * 255.0) as u8;
    let card_bg = if dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, card_fill_alpha)
    } else {
        Color32::from_rgba_unmultiplied(15, 16, 22, (card_fill_alpha / 2).max(10))
    };
    let stroke_alpha = ((theme.app.card_stroke.unwrap_or(0.11).clamp(0.0, 0.45)) * 255.0) as u8;
    let card_stroke = if dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, stroke_alpha)
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, stroke_alpha)
    };
    let chip_bg = color_from_hex(
        theme.app.chip.as_deref(),
        if dark {
            Color32::from_rgba_unmultiplied(118, 118, 128, 56)
        } else {
            Color32::from_rgba_unmultiplied(118, 118, 128, 30)
        },
    );
    let surface_grouped = if dark {
        Color32::from_rgba_unmultiplied(28, 28, 34, 214)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 240)
    };
    let surface_elevated = if dark {
        Color32::from_rgba_unmultiplied(38, 38, 46, 242)
    } else {
        Color32::from_rgba_unmultiplied(245, 245, 250, 248)
    };
    let glass_bg = if dark {
        Color32::from_rgba_unmultiplied(22, 22, 27, 236)
    } else {
        Color32::from_rgba_unmultiplied(250, 250, 254, 240)
    };
    let separator = if dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 24)
    } else {
        Color32::from_rgba_unmultiplied(60, 60, 67, 28)
    };
    let fill_tertiary = if dark {
        Color32::from_rgba_unmultiplied(118, 118, 128, 62)
    } else {
        Color32::from_rgba_unmultiplied(118, 118, 128, 32)
    };
    let switch_on = Color32::from_rgb(52, 199, 89);
    let on_accent = contrast_on(accent);

    ResolvedPalette {
        dark,
        page_bg,
        sidebar_bg,
        bar_bg,
        card_bg,
        card_stroke,
        chip_bg,
        surface_grouped,
        surface_elevated,
        glass_bg,
        separator,
        fill_tertiary,
        switch_on,
        accent,
        on_accent,
        text,
        text_dim,
        text_tertiary,
        card_radius: theme.app.card_radius.unwrap_or(12.0),
        chip_radius: theme.app.chip_radius.unwrap_or(18.0),
        bar_radius: theme.chrome.bar_radius.unwrap_or(16.0),
        bar_height: theme.chrome.bar_height.unwrap_or(72.0),
    }
}

pub fn apply_egui_visuals(ctx: &egui::Context, p: &ResolvedPalette, zoom: f32) {
    let mut visuals = if p.dark { Visuals::dark() } else { Visuals::light() };
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = p.surface_elevated;
    visuals.window_stroke = Stroke::new(0.8, p.separator);
    visuals.faint_bg_color = p.surface_grouped;
    visuals.extreme_bg_color = p.fill_tertiary;
    visuals.selection.bg_fill = p.accent;
    visuals.selection.stroke = Stroke::new(1.5, p.on_accent);
    visuals.override_text_color = Some(p.text);
    visuals.slider_trailing_fill = true;

    let r = CornerRadius::same(p.card_radius.round().clamp(8.0, 18.0) as u8);
    visuals.widgets.noninteractive.bg_fill = p.surface_grouped;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(0.6, p.separator);
    visuals.widgets.noninteractive.corner_radius = r;
    visuals.widgets.inactive.bg_fill = p.fill_tertiary;
    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    visuals.widgets.inactive.corner_radius = r;
    visuals.widgets.hovered.bg_fill = p.accent.gamma_multiply(0.24);
    visuals.widgets.hovered.bg_stroke = Stroke::NONE;
    visuals.widgets.hovered.corner_radius = r;
    visuals.widgets.active.bg_fill = p.accent.gamma_multiply(0.38);
    visuals.widgets.active.bg_stroke = Stroke::NONE;
    visuals.widgets.active.corner_radius = r;

    ctx.set_visuals(visuals);
    ctx.global_style_mut(|st| {
        st.interaction.selectable_labels = false;
        st.spacing.button_padding = egui::vec2(14.0, 10.0);
        st.spacing.item_spacing = egui::vec2(10.0, 10.0);
        st.spacing.interact_size = egui::vec2(44.0, 44.0);
    });
    if (ctx.zoom_factor() - zoom).abs() > 0.02 {
        ctx.set_zoom_factor(zoom.clamp(0.75, 1.8));
    }
}
