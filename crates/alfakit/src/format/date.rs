//! Dates the way the PHP package shows them with Carbon: `format()` with PHP's format
//! characters ([`php_format`], always English, and [`translated_format`], Carbon's
//! `translatedFormat()`), `isoFormat()` with moment-style tokens ([`iso_format_in`]) and
//! `diffForHumans()` ([`diff_for_humans_in`]), in the request's language.
//!
//! Month and day names, meridiems, ordinals, the `L…` formats and the relative-time lines are
//! Carbon's for every language AlfaKit ships (`lang/dates.json`, written by
//! `lang/generate.php` from Carbon itself); another language falls back to English.

use std::collections::HashMap;
use std::sync::OnceLock;

use jiff::civil;
use jiff::tz::TimeZone;
use jiff::{Timestamp, Unit, ZonedDateTime};

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

/// A language's date words, as Carbon has them (`lang/dates.json`). Day lists start on Sunday.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DateNames {
    months: Vec<String>,
    months_short: Vec<String>,
    /// Nominative month names, used unless the day number comes right before the month
    /// (Russian: `5 января`, but `январь 2026`).
    months_standalone: Vec<String>,
    months_short_standalone: Vec<String>,
    months_after_day: bool,
    weekdays: Vec<String>,
    weekdays_short: Vec<String>,
    weekdays_min: Vec<String>,
    /// Nominative day names, used unless the format says `[в] dddd` (Russian).
    weekdays_standalone: Vec<String>,
    weekdays_short_standalone: Vec<String>,
    weekdays_min_standalone: Vec<String>,
    weekdays_after_preposition: bool,
    /// `A` and `a` for each hour.
    meridiem: Vec<String>,
    meridiem_lower: Vec<String>,
    /// `Do` for days 1–31 and `Mo` for months 1–12.
    day_ordinals: Vec<String>,
    month_ordinals: Vec<String>,
    /// The language's own digits for 0–99 (`OD`, `OY`… tokens) and its words for powers of ten.
    alt_numbers: Vec<String>,
    alt_numbers_pow: HashMap<String, String>,
    /// `LT`, `L`, `LL`… as `isoFormat()` patterns.
    formats: HashMap<String, String>,
    /// `diffForHumans()` lines per unit: `{ "day": { "past": ":count day ago|…", "future": … } }`.
    relative: HashMap<String, Relative>,
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
struct Relative {
    past: String,
    future: String,
}

impl DateNames {
    /// The date words of a language code: an exact match (`pt_BR`), else its language (`ar`
    /// for `ar_SA`, `zh_CN` for `zh`), else English.
    pub fn get(locale: &str) -> &'static DateNames {
        static ALL: OnceLock<HashMap<String, DateNames>> = OnceLock::new();

        let all = ALL.get_or_init(|| serde_json::from_str(include_str!("../../lang/dates.json")).unwrap_or_default());
        let code = crate::localization::normalize(locale);
        let language = code.split('_').next().unwrap_or_default();

        all.get(&code)
            .or_else(|| all.get(language))
            .or_else(|| all.iter().filter(|(known, _)| known.split('_').next() == Some(language)).min_by_key(|(known, _)| known.as_str()).map(|(_, names)| names))
            .or_else(|| all.get("en"))
            .unwrap_or_else(|| {
                static EMPTY: OnceLock<DateNames> = OnceLock::new();
                EMPTY.get_or_init(DateNames::default)
            })
    }

    fn pick<'a>(list: &'a [String], standalone: &'a [String], use_standalone: bool, index: usize) -> Option<&'a str> {
        if use_standalone && let Some(name) = standalone.get(index) {
            return Some(name);
        }

        list.get(index).map(String::as_str)
    }

    /// `MMMM` (or `MMM` when `short`) for month 1–12; `context` is the whole format.
    fn month(&self, month: i8, short: bool, context: &str) -> String {
        let index = usize::try_from(month - 1).unwrap_or_default();
        let standalone = self.months_after_day && !day_before_month(context);
        let name = if short { Self::pick(&self.months_short, &self.months_short_standalone, standalone, index) } else { Self::pick(&self.months, &self.months_standalone, standalone, index) };

        name.map_or_else(|| if short { MONTHS[index % 12][..3].to_owned() } else { MONTHS[index % 12].to_owned() }, str::to_owned)
    }

    /// `dddd` / `ddd` / `dd` (`width` 4, 3 or 2) for a date; `context` is the whole format.
    fn weekday(&self, date: &ZonedDateTime, width: usize, context: &str) -> String {
        let index = date.weekday().to_sunday_zero_offset() as usize;
        let standalone = self.weekdays_after_preposition && !weekday_after_preposition(context);
        let name = match width {
            4 => Self::pick(&self.weekdays, &self.weekdays_standalone, standalone, index),
            3 => Self::pick(&self.weekdays_short, &self.weekdays_short_standalone, standalone, index),
            _ => Self::pick(&self.weekdays_min, &self.weekdays_min_standalone, standalone, index),
        };
        let english = DAYS[(index + 6) % 7];

        name.map_or_else(|| english[..width.min(english.len())].to_owned(), str::to_owned)
    }

    fn meridiem(&self, hour: i8, lower: bool) -> String {
        let list = if lower { &self.meridiem_lower } else { &self.meridiem };

        list.get(usize::try_from(hour).unwrap_or_default()).cloned().unwrap_or_else(|| match (hour < 12, lower) {
            (true, false) => "AM".into(),
            (false, false) => "PM".into(),
            (true, true) => "am".into(),
            (false, true) => "pm".into(),
        })
    }

    fn day_ordinal(&self, day: i8) -> String {
        self.day_ordinals.get(usize::try_from(day - 1).unwrap_or_default()).cloned().unwrap_or_else(|| format!("{day}{}", ordinal_suffix(day)))
    }

    fn month_ordinal(&self, month: i8) -> String {
        self.month_ordinals.get(usize::try_from(month - 1).unwrap_or_default()).cloned().unwrap_or_else(|| format!("{month}{}", ordinal_suffix(month)))
    }

    /// Carbon's `translateNumber()`: a number in the language's own digits, when it has them.
    fn alt_number(&self, number: i64) -> String {
        let alt = |index: i64| usize::try_from(index).ok().and_then(|index| self.alt_numbers.get(index)).cloned().unwrap_or_default();

        if let Some(symbol) = usize::try_from(number).ok().and_then(|index| self.alt_numbers.get(index)) {
            return symbol.clone();
        }

        if number > 99 && self.alt_numbers.len() > 99 {
            let mut number = number;
            let mut start = String::new();

            for power in [10_000, 1_000, 100] {
                if number >= power
                    && number < power * 10
                    && let Some(word) = self.alt_numbers_pow.get(&power.to_string())
                {
                    let unit = number / power;
                    number -= unit * power;
                    start.push_str(&if unit > 1 { alt(unit) } else { String::new() });
                    start.push_str(word);
                }
            }

            let mut result = String::new();

            while number > 0 {
                result.insert_str(0, &alt(number % 100));
                number /= 100;
            }

            return start + &result;
        }

        if number > 9 && self.alt_numbers.len() > 9 {
            let mut number = number;
            let mut result = String::new();

            while number > 0 {
                result.insert_str(0, &alt(number % 10));
                number /= 10;
            }

            return result;
        }

        number.to_string()
    }

    /// The `isoFormat()` pattern of a long format token (`LL`).
    fn long_format(&self, token: &str) -> Option<&str> {
        self.formats.get(token).map(String::as_str).or_else(|| long_format(token))
    }
}

/// Carbon's `months_regexp` for Russian, `(DD?o?\.?(\[[^\[\]]*\]|\s)+MMMM?|L{2,4}|l{2,4})`: the
/// format puts a day number right before the month (so the month takes the genitive).
fn day_before_month(context: &str) -> bool {
    if context.contains("LL") || context.contains("ll") {
        return true;
    }

    let bytes = context.as_bytes();

    (0..bytes.len()).filter(|&start| bytes[start] == b'D').any(|start| {
        let mut index = start + 1;

        for optional in *b"Do." {
            if bytes.get(index) == Some(&optional) {
                index += 1;
            }
        }

        let mut separators = 0;

        loop {
            match bytes.get(index) {
                Some(b' ' | b'\t' | b'\n' | b'\r' | b'\x0b' | b'\x0c') => index += 1,
                Some(b'[') => match bytes[index + 1..].iter().position(|byte| *byte == b']' || *byte == b'[') {
                    Some(offset) if bytes[index + 1 + offset] == b']' => index += offset + 2,
                    _ => break,
                },
                _ => break,
            }

            separators += 1;
        }

        separators > 0 && bytes[index..].starts_with(b"MMM")
    })
}

/// Carbon's `weekdays_regexp` for Russian, `\[\s*(В|в)\s*((?:прошлую|следующую|эту)\s*)?\]\s*dddd`:
/// the day follows the preposition `в` (so it takes the accusative).
fn weekday_after_preposition(context: &str) -> bool {
    context.match_indices('[').any(|(start, _)| {
        let rest = context[start + 1..].trim_start();
        let Some(rest) = rest.strip_prefix('В').or_else(|| rest.strip_prefix('в')) else { return false };
        let mut rest = rest.trim_start();

        for word in ["прошлую", "следующую", "эту"] {
            if let Some(after) = rest.strip_prefix(word) {
                rest = after.trim_start();
                break;
            }
        }

        rest.strip_prefix(']').is_some_and(|rest| rest.trim_start().starts_with("dddd"))
    })
}

/// `Carbon::parse()` for the strings records hold: `2026-03-02`, `2026-03-02 22:30:00`,
/// `2026-03-02T22:30:00.000000Z`, `2026-03-02T22:30:00+04:00`, or a time (`17:45:00`, today).
/// A string without an offset is in `app_timezone` (the database's, usually UTC).
pub fn parse(text: &str, app_timezone: &TimeZone, now: Timestamp) -> Option<ZonedDateTime> {
    let text = text.trim();
    let bytes = text.as_bytes();

    let number = |range: std::ops::Range<usize>| -> Option<i64> {
        let part = text.get(range)?;
        (!part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit())).then(|| part.parse().ok()).flatten()
    };

    // A time alone: today in the application's timezone.
    if bytes.len() >= 5 && bytes.get(2) == Some(&b':') && !text.contains('-') {
        let (hour, minute) = (number(0..2)?, number(3..5)?);
        let second = if bytes.len() >= 8 && bytes[5] == b':' { number(6..8)? } else { 0 };

        if bytes.len() != 5 && bytes.len() != 8 {
            return None;
        }

        let today = now.to_zoned_datetime(app_timezone.clone()).date();
        let time = civil::Time::new(i8::try_from(hour).ok()?, i8::try_from(minute).ok()?, i8::try_from(second).ok()?, 0).ok()?;

        return today.to_datetime(time).to_zoned_datetime(app_timezone.clone()).ok();
    }

    if bytes.len() < 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }

    let date = civil::Date::new(i16::try_from(number(0..4)?).ok()?, i8::try_from(number(5..7)?).ok()?, i8::try_from(number(8..10)?).ok()?).ok()?;
    let rest = &text[10..];

    if rest.is_empty() {
        return date.to_datetime(civil::Time::midnight()).to_zoned_datetime(app_timezone.clone()).ok();
    }

    let rest = rest.strip_prefix(['T', ' '])?;
    let rest_bytes = rest.as_bytes();

    if rest_bytes.len() < 5 || rest_bytes[2] != b':' {
        return None;
    }

    let part = |range: std::ops::Range<usize>| -> Option<i8> {
        let piece = rest.get(range)?;
        (piece.bytes().all(|byte| byte.is_ascii_digit())).then(|| piece.parse().ok()).flatten()
    };

    let hour = part(0..2)?;
    let minute = part(3..5)?;
    let mut index = 5;
    let mut second = 0;
    let mut nanosecond = 0;

    if rest_bytes.get(5) == Some(&b':') {
        second = part(6..8)?;
        index = 8;

        if rest_bytes.get(8) == Some(&b'.') {
            let digits: String = rest[9..].chars().take_while(char::is_ascii_digit).collect();
            index = 9 + digits.len();
            let padded = format!("{digits:0<9}");
            nanosecond = padded[..9].parse().ok()?;
        }
    }

    let time = civil::Time::new(hour, minute, second, nanosecond).ok()?;
    let datetime = date.to_datetime(time);
    let zone = &rest[index..];

    let timezone = match zone {
        "" => app_timezone.clone(),
        "Z" | "z" => TimeZone::UTC,
        offset => {
            let sign = match offset.as_bytes().first()? {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            let digits: String = offset[1..].chars().filter(char::is_ascii_digit).collect();
            let hours: i32 = digits.get(0..2)?.parse().ok()?;
            let minutes: i32 = digits.get(2..4).map_or(Some(0), |minutes| minutes.parse().ok())?;

            TimeZone::fixed(jiff::tz::Offset::from_seconds(sign * (hours * 3600 + minutes * 60)).ok()?)
        }
    };

    datetime.to_zoned_datetime(timezone).ok()
}

fn ordinal_suffix(day: i8) -> &'static str {
    match (day % 10, day % 100) {
        (1, 11) | (2, 12) | (3, 13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    }
}

fn hour12(hour: i8) -> i8 {
    match hour % 12 {
        0 => 12,
        other => other,
    }
}

fn offset_text(date: &ZonedDateTime, colon: bool) -> String {
    let seconds = date.offset().seconds();
    let sign = if seconds < 0 { '-' } else { '+' };
    let seconds = seconds.abs();

    if colon { format!("{sign}{:02}:{:02}", seconds / 3600, seconds % 3600 / 60) } else { format!("{sign}{:02}{:02}", seconds / 3600, seconds % 3600 / 60) }
}

fn abbreviation(date: &ZonedDateTime) -> String {
    let info = date.time_zone().to_offset_info(date.timestamp());
    let abbreviation = info.abbreviation();

    if abbreviation.is_empty() || abbreviation.starts_with(['+', '-']) { offset_text(date, true) } else { abbreviation.to_owned() }
}

/// PHP's `DateTime::format()` (and Carbon's `translatedFormat()` in English).
pub fn php_format(date: &ZonedDateTime, format: &str) -> String {
    let mut out = String::new();
    let mut characters = format.chars();
    let weekday = date.weekday().to_monday_zero_offset() as usize;

    while let Some(character) = characters.next() {
        match character {
            'd' => out.push_str(&format!("{:02}", date.day())),
            'D' => out.push_str(&DAYS[weekday][..3]),
            'j' => out.push_str(&date.day().to_string()),
            'l' => out.push_str(DAYS[weekday]),
            'N' => out.push_str(&(weekday + 1).to_string()),
            'S' => out.push_str(ordinal_suffix(date.day())),
            'w' => out.push_str(&((weekday + 1) % 7).to_string()),
            'z' => out.push_str(&(date.day_of_year() - 1).to_string()),
            'W' => out.push_str(&format!("{:02}", date.date().iso_week_date().week())),
            'F' => out.push_str(MONTHS[date.month() as usize - 1]),
            'm' => out.push_str(&format!("{:02}", date.month())),
            'M' => out.push_str(&MONTHS[date.month() as usize - 1][..3]),
            'n' => out.push_str(&date.month().to_string()),
            't' => out.push_str(&date.days_in_month().to_string()),
            'L' => out.push(if date.in_leap_year() { '1' } else { '0' }),
            'o' => out.push_str(&date.date().iso_week_date().year().to_string()),
            'Y' => out.push_str(&date.year().to_string()),
            'y' => out.push_str(&format!("{:02}", date.year() % 100)),
            'a' => out.push_str(if date.hour() < 12 { "am" } else { "pm" }),
            'A' => out.push_str(if date.hour() < 12 { "AM" } else { "PM" }),
            'g' => out.push_str(&hour12(date.hour()).to_string()),
            'G' => out.push_str(&date.hour().to_string()),
            'h' => out.push_str(&format!("{:02}", hour12(date.hour()))),
            'H' => out.push_str(&format!("{:02}", date.hour())),
            'i' => out.push_str(&format!("{:02}", date.minute())),
            's' => out.push_str(&format!("{:02}", date.second())),
            'u' => out.push_str(&format!("{:06}", date.subsec_nanosecond() / 1000)),
            'v' => out.push_str(&format!("{:03}", date.subsec_nanosecond() / 1_000_000)),
            'e' => out.push_str(date.time_zone().iana_name().unwrap_or("UTC")),
            'T' => out.push_str(&abbreviation(date)),
            'P' => out.push_str(&offset_text(date, true)),
            'O' => out.push_str(&offset_text(date, false)),
            'p' => {
                if date.offset().seconds() == 0 {
                    out.push('Z');
                } else {
                    out.push_str(&offset_text(date, true));
                }
            }
            'Z' => out.push_str(&date.offset().seconds().to_string()),
            'c' => out.push_str(&php_format(date, "Y-m-d\\TH:i:sP")),
            'r' => out.push_str(&php_format(date, "D, d M Y H:i:s O")),
            'U' => out.push_str(&date.timestamp().as_second().to_string()),
            '\\' => {
                if let Some(next) = characters.next() {
                    out.push(next);
                }
            }
            other => out.push(other),
        }
    }

    out
}

/// The `isoFormat()` context Carbon's `translatedFormat()` builds from a `format()` pattern:
/// what tells a language which form of a month or day name the pattern needs.
fn translated_context(date: &ZonedDateTime, format: &str, names: &DateNames) -> String {
    let mut context = String::new();
    let mut characters = format.chars();

    while let Some(character) = characters.next() {
        match character {
            '\\' => {
                characters.next();
            }
            'D' => context.push_str("ddd"),
            'l' => context.push_str("dddd"),
            'F' => context.push_str("MMMM"),
            'M' => context.push_str("MMM"),
            'a' | 'A' => context.push(character),
            'S' => context.push_str(&format!("[{}]", ordinal_text(date, names))),
            'm' => context.push_str("MM"),
            'd' => context.push_str("DD"),
            't' | 'j' => context.push('D'),
            'N' | 'w' => context.push('e'),
            'n' => context.push('M'),
            'o' | 'Y' => context.push_str("YYYY"),
            'y' => context.push_str("YY"),
            'g' => context.push('h'),
            'G' => context.push('H'),
            'h' => context.push_str("hh"),
            'H' => context.push_str("HH"),
            'i' => context.push_str("mm"),
            's' => context.push_str("ss"),
            'z' | 'W' | 'L' | 'X' | 'x' | 'B' | 'u' | 'v' | 'E' | 'e' | 'I' | 'O' | 'P' | 'p' | 'Z' | 'c' | 'r' | 'U' | 'T' => context.push(' '),
            other if other.is_ascii_alphabetic() => {
                context.push('\\');
                context.push(other);
            }
            other => context.push(other),
        }
    }

    context
}

/// PHP's `S` in a language: the day's ordinal without its number (`st`, `er`, `日`).
fn ordinal_text(date: &ZonedDateTime, names: &DateNames) -> String {
    names.day_ordinal(date.day()).replace(&date.day().to_string(), "")
}

/// Carbon's `translatedFormat()`: PHP's format characters with the month and day names,
/// ordinal suffixes and meridiems of `locale` (`ar`: `مارس 3, 2026`).
pub fn translated_format(date: &ZonedDateTime, format: &str, locale: &str) -> String {
    let names = DateNames::get(locale);
    let context = translated_context(date, format, names);
    let mut out = String::new();
    let mut characters = format.chars();

    while let Some(character) = characters.next() {
        match character {
            'D' => out.push_str(&names.weekday(date, 3, &context)),
            'l' => out.push_str(&names.weekday(date, 4, &context)),
            'F' => out.push_str(&names.month(date.month(), false, &context)),
            'M' => out.push_str(&names.month(date.month(), true, &context)),
            'S' => out.push_str(&ordinal_text(date, names)),
            'a' => out.push_str(&names.meridiem(date.hour(), true)),
            'A' => out.push_str(&names.meridiem(date.hour(), false)),
            '\\' => {
                if let Some(next) = characters.next() {
                    out.push(next);
                }
            }
            other => {
                let mut buffer = [0; 4];
                out.push_str(&php_format(date, other.encode_utf8(&mut buffer)));
            }
        }
    }

    out
}

/// The English long-date formats of `isoFormat()`.
fn long_format(token: &str) -> Option<&'static str> {
    Some(match token {
        "LT" => "h:mm A",
        "LTS" => "h:mm:ss A",
        "L" => "MM/DD/YYYY",
        "LL" => "MMMM D, YYYY",
        "LLL" => "MMMM D, YYYY h:mm A",
        "LLLL" => "dddd, MMMM D, YYYY h:mm A",
        "l" => "M/D/YYYY",
        "ll" => "MMM D, YYYY",
        "lll" => "MMM D, YYYY h:mm A",
        "llll" => "ddd, MMM D, YYYY h:mm A",
        _ => return None,
    })
}

const ISO_TOKENS: &[&str] = &[
    "OD", "OM", "OY", "OH", "Oh", "Om", "Os", "LLLL", "llll", "LLL", "lll", "LTS", "LL", "ll", "LT", "L", "l", "YYYY", "YY", "MMMM", "MMM", "MM", "Mo", "M", "DDDD", "DDD", "DD", "Do", "D", "dddd",
    "ddd", "dd", "d", "HH", "H", "hh", "h", "mm", "m", "ss", "s", "A", "a", "ZZ", "Z", "X", "x",
];

/// Carbon's `isoFormat()` (moment-style tokens, `[escaped]` text) in English.
pub fn iso_format(date: &ZonedDateTime, format: &str) -> String {
    iso_format_in(date, format, crate::i18n::FALLBACK)
}

/// Carbon's `isoFormat()` in a language: its names, meridiems, ordinals and `L…` formats
/// (`ar`: `LL` is `3 مارس 2026`).
pub fn iso_format_in(date: &ZonedDateTime, format: &str, locale: &str) -> String {
    let names = DateNames::get(locale);

    iso_expand(date, format, format, names, 0)
}

fn iso_expand(date: &ZonedDateTime, format: &str, context: &str, names: &DateNames, depth: u8) -> String {
    let mut out = String::new();
    let mut rest = format;

    while !rest.is_empty() {
        if let Some(escaped) = rest.strip_prefix('[') {
            let end = escaped.find(']').unwrap_or(escaped.len());
            out.push_str(&escaped[..end]);
            rest = escaped.get(end + 1..).unwrap_or_default();
            continue;
        }

        let Some(token) = ISO_TOKENS.iter().find(|token| rest.starts_with(**token)) else {
            let character = rest.chars().next().unwrap_or_default();
            out.push(character);
            rest = &rest[character.len_utf8()..];
            continue;
        };

        rest = &rest[token.len()..];

        if matches!(*token, "LLLL" | "llll" | "LLL" | "lll" | "LTS" | "LL" | "ll" | "LT" | "L" | "l") {
            if depth < 5
                && let Some(long) = names.long_format(token)
            {
                out.push_str(&iso_expand(date, long, context, names, depth + 1));
            }
            continue;
        }

        let text = match *token {
            "OD" => names.alt_number(date.day().into()),
            "OM" => names.alt_number(date.month().into()),
            "OY" => names.alt_number(date.year().into()),
            "OH" => names.alt_number(date.hour().into()),
            "Oh" => names.alt_number(hour12(date.hour()).into()),
            "Om" => names.alt_number(date.minute().into()),
            "Os" => names.alt_number(date.second().into()),
            "YYYY" => date.year().to_string(),
            "YY" => format!("{:02}", date.year() % 100),
            "MMMM" => names.month(date.month(), false, context),
            "MMM" => names.month(date.month(), true, context),
            "MM" => format!("{:02}", date.month()),
            "Mo" => names.month_ordinal(date.month()),
            "M" => date.month().to_string(),
            "DDDD" => format!("{:03}", date.day_of_year()),
            "DDD" => date.day_of_year().to_string(),
            "DD" => format!("{:02}", date.day()),
            "Do" => names.day_ordinal(date.day()),
            "D" => date.day().to_string(),
            "dddd" => names.weekday(date, 4, context),
            "ddd" => names.weekday(date, 3, context),
            "dd" => names.weekday(date, 2, context),
            "d" => date.weekday().to_sunday_zero_offset().to_string(),
            "HH" => format!("{:02}", date.hour()),
            "H" => date.hour().to_string(),
            "hh" => format!("{:02}", hour12(date.hour())),
            "h" => hour12(date.hour()).to_string(),
            "mm" => format!("{:02}", date.minute()),
            "m" => date.minute().to_string(),
            "ss" => format!("{:02}", date.second()),
            "s" => date.second().to_string(),
            "A" => names.meridiem(date.hour(), false),
            "a" => names.meridiem(date.hour(), true),
            "ZZ" => offset_text(date, false),
            "Z" => offset_text(date, true),
            "X" => date.timestamp().as_second().to_string(),
            "x" => date.timestamp().as_millisecond().to_string(),
            _ => String::new(),
        };

        out.push_str(&text);
    }

    out
}

/// Carbon's `diffForHumans()` against `now` in English: the largest whole unit, `… ago` or
/// `… from now`.
pub fn diff_for_humans(date: &ZonedDateTime, now: Timestamp) -> String {
    diff_for_humans_in(date, now, crate::i18n::FALLBACK)
}

/// Carbon's `diffForHumans()` against `now` in a language (`ar`: `منذ 3 أيام`).
pub fn diff_for_humans_in(date: &ZonedDateTime, now: Timestamp, locale: &str) -> String {
    let now = now.to_zoned_datetime(date.time_zone().clone());
    let past = date.timestamp() <= now.timestamp();
    let span = if past { date.until((Unit::Year, &now)) } else { now.until((Unit::Year, date)) };
    let Ok(span) = span else {
        return String::new();
    };

    let days = i64::from(span.get_days());
    let units: [(i64, &str); 7] = [
        (i64::from(span.get_years()), "year"),
        (i64::from(span.get_months()), "month"),
        (days / 7, "week"),
        (days % 7, "day"),
        (i64::from(span.get_hours()), "hour"),
        (span.get_minutes(), "minute"),
        (span.get_seconds(), "second"),
    ];

    let (count, unit) = units.iter().find(|(count, _)| *count != 0).copied().unwrap_or((0, "second"));

    relative(count.abs(), unit, !past, locale)
}

/// `count` units (`year`, `month`, `week`, `day`, `hour`, `minute`, `second`) ago, or from now
/// when `future`, in a language: `relative(3, "day", false, "ar")` is `منذ 3 أيام`.
pub fn relative(count: i64, unit: &str, future: bool, locale: &str) -> String {
    let names = DateNames::get(locale);

    match names.relative.get(unit) {
        Some(lines) => {
            let line = if future { &lines.future } else { &lines.past };
            let count_text = count.to_string();

            // Carbon translates with Symfony's plural rules, which differ from Laravel's in
            // one shipped language: Brazilian Portuguese counts 0 as singular (`há 0 segundo`).
            let plural_locale = if crate::localization::normalize(locale) == "pt_BR" { "fr" } else { locale };

            crate::i18n::select_plural(line, count, plural_locale).replace(":count", &count_text)
        }
        None => {
            let plural = if count == 1 { "" } else { "s" };

            if future { format!("{count} {unit}{plural} from now") } else { format!("{count} {unit}{plural} ago") }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_like_carbon() {
        let now: Timestamp = "2026-12-08T12:00:00Z".parse().unwrap_or(Timestamp::UNIX_EPOCH);
        let dubai = TimeZone::get("Asia/Dubai").unwrap_or(TimeZone::UTC);
        let date = parse("2026-03-02 22:30:00", &TimeZone::UTC, now).map(|date| date.with_time_zone(dubai));
        let Some(date) = date else { panic!("parse") };

        assert_eq!(php_format(&date, "M j, Y"), "Mar 3, 2026");
        assert_eq!(php_format(&date, "M j, Y H:i"), "Mar 3, 2026 02:30");
        assert_eq!(iso_format(&date, "L"), "03/03/2026");
        assert_eq!(iso_format(&date, "LLL"), "March 3, 2026 2:30 AM");
        assert_eq!(iso_format(&date, "LT"), "2:30 AM");
        assert_eq!(iso_format(&date, "dddd D MMMM YYYY"), "Tuesday 3 March 2026");
        assert_eq!(diff_for_humans(&date, now), "9 months ago");
    }
}
