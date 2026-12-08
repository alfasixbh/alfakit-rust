//! Formatting for display: numbers, money, dates and text, the way the PHP package formats
//! them for the panel's locale, currency and timezone (`NumberFormat`, `Currency`, Carbon,
//! `Str::limit()`). [`Formatting`] is the context a [`Scope`](crate::Scope) carries.

pub mod date;
pub mod locale;
pub mod number;

use jiff::Timestamp;
use jiff::tz::TimeZone;

pub use locale::LocaleData;

/// The locale, currency and timezones values are shown in.
#[derive(Clone, Debug)]
pub struct Formatting {
    /// The application locale (`en`, `de`, `fr`…).
    pub locale: String,
    /// The panel's default currency (`USD`).
    pub currency: String,
    /// The panel's display timezone (`Asia/Dubai`).
    pub timezone: String,
    /// The timezone dates without an offset are stored in (`app.timezone`, usually UTC).
    pub app_timezone: String,
    /// "Now" for relative dates; the clock when `None` (tests freeze it).
    pub now: Option<Timestamp>,
}

impl Default for Formatting {
    fn default() -> Self {
        Self { locale: "en".into(), currency: "USD".into(), timezone: "UTC".into(), app_timezone: "UTC".into(), now: None }
    }
}

impl Formatting {
    /// PHP's `now()`.
    pub fn now(&self) -> Timestamp {
        self.now.unwrap_or_else(Timestamp::now)
    }

    /// PHP's `localeData()`.
    pub fn locale_data(&self) -> &'static LocaleData {
        LocaleData::get(&self.locale)
    }

    /// The display timezone (UTC when the name is unknown).
    pub fn display_timezone(&self) -> TimeZone {
        timezone(&self.timezone)
    }

    /// PHP's `storageTimezone()`.
    pub fn storage_timezone(&self) -> TimeZone {
        timezone(&self.app_timezone)
    }
}

/// A timezone by IANA name; UTC when unknown.
pub fn timezone(name: &str) -> TimeZone {
    TimeZone::get(name).unwrap_or(TimeZone::UTC)
}

/// `mb_strwidth()` of one character: East Asian wide and fullwidth characters count 2.
fn char_width(character: char) -> usize {
    let code = u32::from(character);
    let wide = matches!(code,
        0x1100..=0x115F | 0x231A..=0x231B | 0x2329..=0x232A | 0x23E9..=0x23EC | 0x23F0 | 0x23F3 | 0x25FD..=0x25FE | 0x2614..=0x2615 | 0x2648..=0x2653 | 0x267F | 0x2693 | 0x26A1
        | 0x26AA..=0x26AB | 0x26BD..=0x26BE | 0x26C4..=0x26C5 | 0x26CE | 0x26D4 | 0x26EA | 0x26F2..=0x26F3 | 0x26F5 | 0x26FA | 0x26FD | 0x2705 | 0x270A..=0x270B | 0x2728 | 0x274C
        | 0x274E | 0x2753..=0x2755 | 0x2757 | 0x2795..=0x2797 | 0x27B0 | 0x27BF | 0x2B1B..=0x2B1C | 0x2B50 | 0x2B55 | 0x2E80..=0x303E | 0x3041..=0x33FF | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF | 0xA000..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 | 0x1F300..=0x1F64F | 0x1F900..=0x1F9FF
        | 0x20000..=0x3FFFD);

    if wide { 2 } else { 1 }
}

/// `Str::limit()`: cuts text wider than `limit` (in display width) and adds `end`.
pub fn limit(text: &str, limit: usize, end: &str) -> String {
    if text.chars().map(char_width).sum::<usize>() <= limit {
        return text.to_owned();
    }

    let mut width = 0;
    let mut cut = String::new();

    for character in text.chars() {
        width += char_width(character);

        if width > limit {
            break;
        }

        cut.push(character);
    }

    format!("{}{end}", cut.trim_end())
}

/// `Str::words()`: keeps the first `words` words and adds `end` when there were more.
pub fn words(text: &str, words: usize, end: &str) -> String {
    let mut count = 0;
    let mut cut_at = None;
    let mut in_word = false;
    let start = text.len() - text.trim_start().len();

    for (index, character) in text.char_indices().skip_while(|(index, _)| *index < start) {
        if character.is_whitespace() {
            in_word = false;
            continue;
        }

        if !in_word {
            in_word = true;
            count += 1;

            if count > words {
                cut_at = Some(index);
                break;
            }
        }
    }

    match cut_at {
        Some(index) if words > 0 => format!("{}{end}", text[..index].trim_end()),
        _ => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_text() {
        assert_eq!(limit("The quick brown fox", 10, "…"), "The quick…");
        assert_eq!(limit("Zoë – naïve café ☕ déjà vu", 8, "…"), "Zoë – na…");
        assert_eq!(words("The quick brown fox jumps", 3, "…"), "The quick brown…");
        assert_eq!(words("one two", 3, "…"), "one two");
    }
}
