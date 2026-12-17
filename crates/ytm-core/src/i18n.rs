use fluent_bundle::{FluentArgs, FluentBundle, FluentResource};
use std::collections::HashMap;
use std::sync::OnceLock;
use unic_langid::LanguageIdentifier;

pub struct LocaleInfo {
    pub code: &'static str,
    pub native_name: &'static str,
    pub ftl: &'static str,
    pub rtl: bool,
}

pub static LOCALES: &[LocaleInfo] = &[
    LocaleInfo { code: "en", native_name: "English", ftl: include_str!("../../../assets/locales/en.ftl"), rtl: false },
    LocaleInfo { code: "ar", native_name: "العربية", ftl: include_str!("../../../assets/locales/ar.ftl"), rtl: true },
    LocaleInfo { code: "de", native_name: "Deutsch", ftl: include_str!("../../../assets/locales/de.ftl"), rtl: false },
    LocaleInfo { code: "es", native_name: "Español", ftl: include_str!("../../../assets/locales/es.ftl"), rtl: false },
    LocaleInfo { code: "fr", native_name: "Français", ftl: include_str!("../../../assets/locales/fr.ftl"), rtl: false },
    LocaleInfo { code: "he", native_name: "עברית", ftl: include_str!("../../../assets/locales/he.ftl"), rtl: true },
    LocaleInfo { code: "hi", native_name: "हिन्दी", ftl: include_str!("../../../assets/locales/hi.ftl"), rtl: false },
    LocaleInfo { code: "id", native_name: "Bahasa Indonesia", ftl: include_str!("../../../assets/locales/id.ftl"), rtl: false },
    LocaleInfo { code: "it", native_name: "Italiano", ftl: include_str!("../../../assets/locales/it.ftl"), rtl: false },
    LocaleInfo { code: "ja", native_name: "日本語", ftl: include_str!("../../../assets/locales/ja.ftl"), rtl: false },
    LocaleInfo { code: "ko", native_name: "한국어", ftl: include_str!("../../../assets/locales/ko.ftl"), rtl: false },
    LocaleInfo { code: "nl", native_name: "Nederlands", ftl: include_str!("../../../assets/locales/nl.ftl"), rtl: false },
    LocaleInfo { code: "pl", native_name: "Polski", ftl: include_str!("../../../assets/locales/pl.ftl"), rtl: false },
    LocaleInfo { code: "pt-BR", native_name: "Português (Brasil)", ftl: include_str!("../../../assets/locales/pt-BR.ftl"), rtl: false },
    LocaleInfo { code: "pt-PT", native_name: "Português (Portugal)", ftl: include_str!("../../../assets/locales/pt-PT.ftl"), rtl: false },
    LocaleInfo { code: "ru", native_name: "Русский", ftl: include_str!("../../../assets/locales/ru.ftl"), rtl: false },
    LocaleInfo { code: "th", native_name: "ไทย", ftl: include_str!("../../../assets/locales/th.ftl"), rtl: false },
    LocaleInfo { code: "tr", native_name: "Türkçe", ftl: include_str!("../../../assets/locales/tr.ftl"), rtl: false },
    LocaleInfo { code: "uk", native_name: "Українська", ftl: include_str!("../../../assets/locales/uk.ftl"), rtl: false },
    LocaleInfo { code: "vi", native_name: "Tiếng Việt", ftl: include_str!("../../../assets/locales/vi.ftl"), rtl: false },
    LocaleInfo { code: "zh-CN", native_name: "简体中文", ftl: include_str!("../../../assets/locales/zh-CN.ftl"), rtl: false },
    LocaleInfo { code: "zh-TW", native_name: "繁體中文", ftl: include_str!("../../../assets/locales/zh-TW.ftl"), rtl: false },
];

pub struct I18n {
    active: FluentBundle<FluentResource>,
    fallback: FluentBundle<FluentResource>,
    pub code: String,
    pub rtl: bool,
}

static ENGLISH_BUNDLE: OnceLock<HashMap<String, String>> = OnceLock::new();

fn build_bundle(code: &str, ftl: &str) -> FluentBundle<FluentResource> {
    let lang: LanguageIdentifier = code.parse().unwrap_or_else(|_| "en".parse().expect("valid en"));
    let mut bundle = FluentBundle::new(vec![lang]);
    bundle.set_use_isolating(false);
    let res = match FluentResource::try_new(ftl.to_string()) {
        Ok(r) => r,
        Err((r, _)) => r,
    };
    let _ = bundle.add_resource(res);
    bundle
}

impl I18n {
    pub fn new(preferred: Option<&str>) -> Self {
        let code = resolve_locale_code(preferred);
        let info = LOCALES.iter().find(|l| l.code == code).unwrap_or(&LOCALES[0]);
        let active = build_bundle(info.code, info.ftl);
        let fallback = build_bundle("en", LOCALES[0].ftl);
        Self {
            active,
            fallback,
            code: info.code.to_string(),
            rtl: info.rtl,
        }
    }

    pub fn t(&self, id: &str) -> String {
        self.t_args(id, None)
    }

    pub fn t_args(&self, id: &str, args: Option<&FluentArgs<'_>>) -> String {
        for bundle in [&self.active, &self.fallback] {
            if let Some(msg) = bundle.get_message(id)
                && let Some(pattern) = msg.value()
            {
                let mut errors = Vec::new();
                let formatted = bundle.format_pattern(pattern, args, &mut errors);
                return formatted.into_owned();
            }
        }
        id.to_string()
    }
}

pub fn resolve_locale_code(preferred: Option<&str>) -> &'static str {
    let Some(raw) = preferred.map(str::trim).filter(|s| !s.is_empty() && *s != "system") else {
        return "en";
    };
    if let Some(exact) = LOCALES.iter().find(|l| l.code.eq_ignore_ascii_case(raw)) {
        return exact.code;
    }
    let norm = raw.replace('_', "-");
    if norm.eq_ignore_ascii_case("pt-br") || norm.eq_ignore_ascii_case("pt") {
        return "pt-BR";
    }
    if norm.eq_ignore_ascii_case("zh-tw") || norm.eq_ignore_ascii_case("zh-hk") || norm.eq_ignore_ascii_case("zh-hant") {
        return "zh-TW";
    }
    if norm.starts_with("zh") {
        return "zh-CN";
    }
    let prefix = norm.split('-').next().unwrap_or("en");
    if prefix.eq_ignore_ascii_case("iw") {
        return "he";
    }
    LOCALES
        .iter()
        .find(|l| l.code.eq_ignore_ascii_case(prefix))
        .map(|l| l.code)
        .unwrap_or("en")
}

pub fn en_defaults() -> &'static HashMap<String, String> {
    ENGLISH_BUNDLE.get_or_init(|| {
        let mut map = HashMap::new();
        for line in LOCALES[0].ftl.lines() {
            if let Some((k, v)) = line.split_once(" = ") {
                let key = k.trim();
                if !key.starts_with('#') && !key.is_empty() {
                    map.insert(key.to_string(), v.trim().to_string());
                }
            }
        }
        map
    })
}
