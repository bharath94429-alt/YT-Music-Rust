use egui::{FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

static INTER_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/Inter-Regular.ttf");
static INTER_MEDIUM: &[u8] = include_bytes!("../../../assets/fonts/Inter-Medium.ttf");
static INTER_SEMIBOLD: &[u8] = include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf");
static INTER_EXTRABOLD: &[u8] = include_bytes!("../../../assets/fonts/Inter-ExtraBold.ttf");
static INTER_LIGHT: &[u8] = include_bytes!("../../../assets/fonts/Inter-Light.ttf");

static DM_SANS_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/DMSans-Regular.ttf");
static DM_SANS_MEDIUM: &[u8] = include_bytes!("../../../assets/fonts/DMSans-Medium.ttf");
static DM_SANS_SEMIBOLD: &[u8] = include_bytes!("../../../assets/fonts/DMSans-SemiBold.ttf");
static DM_SANS_BOLD: &[u8] = include_bytes!("../../../assets/fonts/DMSans-Bold.ttf");

static GOOGLE_SANS_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/GoogleSansFlex-Regular.ttf");
static GOOGLE_SANS_MEDIUM: &[u8] = include_bytes!("../../../assets/fonts/GoogleSansFlex-Medium.ttf");
static GOOGLE_SANS_SEMIBOLD: &[u8] = include_bytes!("../../../assets/fonts/GoogleSansFlex-SemiBold.ttf");
static GOOGLE_SANS_BOLD: &[u8] = include_bytes!("../../../assets/fonts/GoogleSansFlex-Bold.ttf");

static FIGTREE_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/Figtree-Regular.ttf");
static FIGTREE_MEDIUM: &[u8] = include_bytes!("../../../assets/fonts/Figtree-Medium.ttf");
static FIGTREE_SEMIBOLD: &[u8] = include_bytes!("../../../assets/fonts/Figtree-SemiBold.ttf");
static FIGTREE_EXTRABOLD: &[u8] = include_bytes!("../../../assets/fonts/Figtree-ExtraBold.ttf");

static INSTRUMENT_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/InstrumentSans-Regular.ttf");
static INSTRUMENT_MEDIUM: &[u8] = include_bytes!("../../../assets/fonts/InstrumentSans-Medium.ttf");
static INSTRUMENT_SEMIBOLD: &[u8] = include_bytes!("../../../assets/fonts/InstrumentSans-SemiBold.ttf");

static LUCIDE: &[u8] = include_bytes!("../../../assets/fonts/lucide.ttf");

pub const FONT_NAMES: &[(&str, &str)] = &[
    ("Inter", "Inter"),
    ("DM Sans", "DM Sans"),
    ("Google Sans Flex", "Google Sans Flex"),
    ("Figtree", "Figtree"),
    ("Instrument Sans", "Instrument Sans"),
];

pub fn install_fonts(ctx: &egui::Context, active_font: Option<&str>) {
    let mut defs = FontDefinitions::default();

    let entries: [(&str, &[u8]); 21] = [
        ("inter-regular", INTER_REGULAR),
        ("inter-medium", INTER_MEDIUM),
        ("inter-semibold", INTER_SEMIBOLD),
        ("inter-extrabold", INTER_EXTRABOLD),
        ("inter-light", INTER_LIGHT),
        ("dmsans-regular", DM_SANS_REGULAR),
        ("dmsans-medium", DM_SANS_MEDIUM),
        ("dmsans-semibold", DM_SANS_SEMIBOLD),
        ("dmsans-bold", DM_SANS_BOLD),
        ("gsans-regular", GOOGLE_SANS_REGULAR),
        ("gsans-medium", GOOGLE_SANS_MEDIUM),
        ("gsans-semibold", GOOGLE_SANS_SEMIBOLD),
        ("gsans-bold", GOOGLE_SANS_BOLD),
        ("figtree-regular", FIGTREE_REGULAR),
        ("figtree-medium", FIGTREE_MEDIUM),
        ("figtree-semibold", FIGTREE_SEMIBOLD),
        ("figtree-extrabold", FIGTREE_EXTRABOLD),
        ("instrument-regular", INSTRUMENT_REGULAR),
        ("instrument-medium", INSTRUMENT_MEDIUM),
        ("instrument-semibold", INSTRUMENT_SEMIBOLD),
        ("lucide", LUCIDE),
    ];

    for (name, bytes) in entries {
        defs.font_data
            .insert(name.to_string(), Arc::new(FontData::from_static(bytes)));
    }

    let primary = match active_font.unwrap_or("Inter").to_lowercase().as_str() {
        s if s.contains("dm sans") => "dmsans-regular",
        s if s.contains("google") => "gsans-regular",
        s if s.contains("figtree") => "figtree-regular",
        s if s.contains("instrument") => "instrument-regular",
        _ => "inter-regular",
    };

    let bold = match active_font.unwrap_or("Inter").to_lowercase().as_str() {
        s if s.contains("dm sans") => "dmsans-bold",
        s if s.contains("google") => "gsans-bold",
        s if s.contains("figtree") => "figtree-extrabold",
        s if s.contains("instrument") => "instrument-semibold",
        _ => "inter-semibold",
    };

    #[cfg(target_os = "android")]
    let mut loaded_android_fallbacks: Vec<String> = Vec::new();
    #[cfg(target_os = "android")]
    {
        for (id, path) in [
            ("android-tamil", "/system/fonts/NotoSansTamil-VF.ttf"),
            ("android-devanagari", "/system/fonts/NotoSansDevanagari-VF.ttf"),
            ("android-arabic", "/system/fonts/NotoNaskhArabic-Regular.ttf"),
            ("android-bengali", "/system/fonts/NotoSansBengali-VF.ttf"),
            ("android-telugu", "/system/fonts/NotoSansTelugu-VF.ttf"),
            ("android-malayalam", "/system/fonts/NotoSansMalayalam-VF.ttf"),
            ("android-kannada", "/system/fonts/NotoSansKannada-VF.ttf"),
            ("android-thai", "/system/fonts/NotoSansThai-Regular.ttf"),
            ("android-hebrew", "/system/fonts/NotoSansHebrew-Regular.ttf"),
            ("android-cjk", "/system/fonts/NotoSansCJK-Regular.ttc"),
            ("android-symbols-1", "/system/fonts/NotoSansSymbols-Regular-Subsetted.ttf"),
            ("android-symbols-2", "/system/fonts/NotoSansSymbols-Regular-Subsetted2.ttf"),
        ] {
            if let Ok(bytes) = std::fs::read(path) {
                defs.font_data.insert(id.to_string(), Arc::new(FontData::from_owned(bytes)));
                loaded_android_fallbacks.push(id.to_string());
            }
        }
    }

    let prop = defs
        .families
        .entry(FontFamily::Proportional)
        .or_default();
    prop.insert(0, "lucide".to_string());
    for extra in {
        #[cfg(target_os = "android")]
        {
            loaded_android_fallbacks
        }
        #[cfg(not(target_os = "android"))]
        {
            Vec::<String>::new()
        }
    } {
        prop.push(extra);
    }
    prop.insert(0, "inter-regular".to_string());
    prop.insert(0, primary.to_string());

    defs.families.insert(
        FontFamily::Name("bold".into()),
        vec![
            bold.to_string(),
            "inter-extrabold".to_string(),
            "lucide".to_string(),
        ],
    );
    defs.families.insert(
        FontFamily::Name("display".into()),
        vec![
            "inter-extrabold".to_string(),
            "gsans-bold".to_string(),
            "lucide".to_string(),
        ],
    );
    defs.families.insert(
        FontFamily::Name("medium".into()),
        vec![
            "inter-medium".to_string(),
            "dmsans-medium".to_string(),
            "lucide".to_string(),
        ],
    );
    defs.families.insert(
        FontFamily::Name("light".into()),
        vec!["inter-light".to_string(), "lucide".to_string()],
    );

    ctx.set_fonts(defs);
}

/// Strips supplementary-plane color emojis and variation selectors when running without a color-emoji
/// bitmap rasterizer (e.g. Android `ab_glyph`) so section headings never render `[NO GLYPH]` boxes.
pub fn sanitize_display_text(input: &str) -> String {
    if !cfg!(target_os = "android") {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut prev_space = false;
    for ch in input.chars() {
        let cp = ch as u32;
        if cp >= 0x1F000
            || matches!(
                ch,
                '\u{FE0E}' | '\u{FE0F}' | '\u{200D}' | '\u{20E3}' | '\u{2600}'..='\u{26FF}' | '\u{2700}'..='\u{27BF}'
            ) && !matches!(ch, '♪' | '♫' | '★' | '☆' | '✓' | '✔' | '✕' | '✖' | '♥' | '❤')
        {
            continue;
        }
        if ch == ' ' {
            if !prev_space && !out.is_empty() {
                out.push(' ');
            }
            prev_space = true;
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    while out.ends_with(' ') {
        out.pop();
    }
    out
}
