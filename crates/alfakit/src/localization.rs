//! A panel's languages, currency and time zone (the `localization` prop), and how the
//! request's language is picked: the language switcher's choice (session), the user's
//! browser (`Accept-Language`), else the panel's default.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::{Value, json};

/// The session key that keeps the language the user picked (as in PHP).
pub const SESSION_KEY: &str = "alfakit.locale";

/// Where the language switcher shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SwitcherPosition {
    #[default]
    UserMenu,
    Topbar,
    Both,
    Hidden,
}

impl SwitcherPosition {
    /// The value the renderers read.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UserMenu => "user-menu",
            Self::Topbar => "topbar",
            Self::Both => "both",
            Self::Hidden => "hidden",
        }
    }
}

/// A language of the panel: `Locale::new("ar")`. Its label, direction and first day of the
/// week come from ICU data for the languages AlfaKit ships (`lang/locales.json`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Locale {
    code: String,
    label: Option<String>,
    direction: Option<&'static str>,
    first_day_of_week: Option<u8>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct KnownLocale {
    label: String,
    direction: String,
    first_day_of_week: u8,
}

fn known() -> &'static HashMap<String, KnownLocale> {
    static KNOWN: OnceLock<HashMap<String, KnownLocale>> = OnceLock::new();

    KNOWN.get_or_init(|| serde_json::from_str(include_str!("../lang/locales.json")).unwrap_or_default())
}

const RTL_LANGUAGES: &[&str] = &["ar", "fa", "he", "ur", "ps", "sd", "ug", "yi", "dv", "ckb"];

impl Locale {
    /// A language by code (`ar`, `pt_BR`, `en-US`).
    pub fn new(code: &str) -> Self {
        Self { code: normalize(code), label: None, direction: None, first_day_of_week: None }
    }

    /// The name shown in the switcher (default: the language's own name, `العربية`).
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Forces the text direction.
    #[must_use]
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.direction = Some(if rtl { "rtl" } else { "ltr" });
        self
    }

    /// 0 = Sunday … 6 = Saturday.
    #[must_use]
    pub fn first_day_of_week(mut self, day: u8) -> Self {
        self.first_day_of_week = Some(day.min(6));
        self
    }

    /// The normalised code (`pt_BR`).
    pub fn code(&self) -> &str {
        &self.code
    }

    /// The language part of the code (`pt`).
    pub fn language(&self) -> &str {
        self.code.split('_').next().unwrap_or(&self.code)
    }

    fn known(&self) -> Option<&'static KnownLocale> {
        known().get(&self.code).or_else(|| known().get(self.language()))
    }

    /// The BCP 47 tag (`pt-BR`).
    pub fn tag(&self) -> String {
        self.code.replace('_', "-")
    }

    /// The name shown in the switcher.
    pub fn label_text(&self) -> String {
        self.label.clone().or_else(|| self.known().map(|known| known.label.clone())).unwrap_or_else(|| self.code.clone())
    }

    /// `ltr` or `rtl`.
    pub fn direction(&self) -> &'static str {
        if let Some(direction) = self.direction {
            return direction;
        }

        match self.known() {
            Some(known) if known.direction == "rtl" => "rtl",
            Some(_) => "ltr",
            None if RTL_LANGUAGES.contains(&self.language()) => "rtl",
            None => "ltr",
        }
    }

    /// The first day of the week (0 = Sunday).
    pub fn first_day(&self) -> u8 {
        self.first_day_of_week.or_else(|| self.known().map(|known| known.first_day_of_week)).unwrap_or(1)
    }

    /// `LocaleSchema`.
    pub fn schema(&self) -> Value {
        json!({ "code": self.code, "tag": self.tag(), "label": self.label_text(), "direction": self.direction() })
    }
}

impl From<&str> for Locale {
    fn from(code: &str) -> Self {
        Self::new(code)
    }
}

/// `en-us` → `en_US`, `zh-hans-cn` → `zh_Hans_CN`, as PHP's `Locale::normalize`.
pub fn normalize(code: &str) -> String {
    let mut parts = code.trim().split(['_', '-']);
    let mut normalized = vec![parts.next().unwrap_or_default().to_lowercase()];

    for part in parts {
        normalized.push(match part.len() {
            4 if part.chars().all(char::is_alphabetic) => crate::support::headline(&part.to_lowercase()),
            0..=3 => part.to_uppercase(),
            _ => part.to_owned(),
        });
    }

    normalized.join("_")
}

/// The panel's localization options.
#[derive(Clone, Debug)]
pub struct Localization {
    pub(crate) locales: Vec<Locale>,
    pub(crate) default_locale: Option<String>,
    pub(crate) switcher: Option<bool>,
    pub(crate) switcher_position: SwitcherPosition,
    pub(crate) detect_browser_locale: bool,
    pub(crate) currency: String,
    pub(crate) timezone: String,
    pub(crate) fallback_locale: String,
}

impl Default for Localization {
    fn default() -> Self {
        Self {
            locales: Vec::new(),
            default_locale: None,
            switcher: None,
            switcher_position: SwitcherPosition::UserMenu,
            detect_browser_locale: true,
            currency: "USD".into(),
            timezone: "UTC".into(),
            fallback_locale: crate::i18n::FALLBACK.into(),
        }
    }
}

impl Localization {
    /// The panel's languages; English alone when none are set.
    pub fn locales(&self) -> Vec<Locale> {
        if self.locales.is_empty() {
            vec![Locale::new(self.default_locale.as_deref().unwrap_or(crate::i18n::FALLBACK))]
        } else {
            self.locales.clone()
        }
    }

    /// The language used when nothing else picks one.
    pub fn default_locale(&self) -> Locale {
        let locales = self.locales();
        let preferred = normalize(self.default_locale.as_deref().unwrap_or(crate::i18n::FALLBACK));

        locales.iter().find(|locale| locale.code == preferred).cloned().unwrap_or_else(|| locales[0].clone())
    }

    /// Whether the language switcher shows.
    pub fn has_switcher(&self) -> bool {
        self.switcher.unwrap_or(self.locales().len() > 1)
    }

    /// The panel language that matches a code: exact, else the same language.
    pub fn find(&self, candidate: &str) -> Option<Locale> {
        let code = normalize(candidate);
        let locales = self.locales();
        let language = code.split('_').next().unwrap_or_default().to_owned();

        locales
            .iter()
            .find(|locale| locale.code == code)
            .or_else(|| locales.iter().find(|locale| locale.code == language))
            .or_else(|| locales.iter().find(|locale| locale.language() == language))
            .cloned()
    }

    /// The request's language: the switcher's pick (session), the browser's languages
    /// (`Accept-Language`), else the default.
    pub fn resolve(&self, picked: Option<&str>, accept_language: Option<&str>) -> Locale {
        if let Some(locale) = picked.and_then(|picked| self.find(picked)) {
            return locale;
        }

        if self.detect_browser_locale
            && let Some(header) = accept_language
        {
            for candidate in browser_languages(header) {
                if let Some(locale) = self.find(&candidate) {
                    return locale;
                }
            }
        }

        self.default_locale()
    }

    /// `LocalizationSchema` for the request's language.
    pub fn schema(&self, current: &Locale, has_topbar: bool) -> Value {
        let switcher = self.has_switcher();
        let mut position = self.switcher_position;

        // Sidebar layouts without a top bar keep the button on phones' slim bar only, so
        // desktop users also get the user menu entry (as in PHP).
        if position == SwitcherPosition::Topbar && !has_topbar {
            position = SwitcherPosition::Both;
        }

        let mut schema = current.schema();
        let object = schema.as_object_mut().expect("a locale schema is an object");
        object.insert("fallbackLocale".into(), json!(self.fallback_locale));
        object.insert("firstDayOfWeek".into(), json!(current.first_day()));
        object.insert("currency".into(), json!(self.currency));
        object.insert("timezone".into(), json!(self.timezone));
        object.insert("switcher".into(), json!(switcher));
        object.insert("switcherPosition".into(), json!(position.as_str()));
        object.insert("locales".into(), if switcher { self.locales().iter().map(Locale::schema).collect() } else { json!([]) });

        schema
    }
}

/// `Accept-Language: ar-BH,ar;q=0.9,en;q=0.8` → `["ar_BH", "ar", "en"]`, by quality.
fn browser_languages(header: &str) -> Vec<String> {
    let mut languages: Vec<(f32, usize, String)> = header
        .split(',')
        .enumerate()
        .filter_map(|(index, part)| {
            let mut pieces = part.trim().split(';');
            let code = pieces.next()?.trim();
            let quality = pieces
                .find_map(|piece| piece.trim().strip_prefix("q=").and_then(|q| q.parse::<f32>().ok()))
                .unwrap_or(1.0);

            (!code.is_empty() && code != "*").then(|| (quality, index, normalize(code)))
        })
        .collect();

    languages.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));

    languages.into_iter().map(|(_, _, code)| code).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_and_describes_languages() {
        let localization = Localization { locales: vec![Locale::new("en"), Locale::new("ar")], ..Localization::default() };

        assert_eq!(localization.resolve(Some("ar"), None).code(), "ar");
        assert_eq!(localization.resolve(None, Some("ar-BH,ar;q=0.9,en;q=0.8")).code(), "ar");
        assert_eq!(localization.resolve(Some("xx"), Some("fr")).code(), "en");
        assert_eq!(Locale::new("ar").direction(), "rtl");
        assert_eq!(Locale::new("ar").label_text(), "العربية");
        assert_eq!(normalize("pt-br"), "pt_BR");
        assert!(localization.has_switcher());
    }
}
