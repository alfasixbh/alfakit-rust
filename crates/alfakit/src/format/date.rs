//! Dates the way the PHP package shows them with Carbon: `format()` with PHP's format
//! characters, `isoFormat()` with moment-style tokens, and `diffForHumans()`. English names;
//! other locales fall back to them.

use jiff::civil;
use jiff::tz::TimeZone;
use jiff::{Timestamp, Unit, ZonedDateTime};

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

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
    "LLLL", "llll", "LLL", "lll", "LTS", "LL", "ll", "LT", "L", "l", "YYYY", "YY", "MMMM", "MMM", "MM", "Mo", "M", "DDDD", "DDD", "DD", "Do", "D", "dddd", "ddd", "dd", "d", "HH", "H", "hh", "h",
    "mm", "m", "ss", "s", "A", "a", "ZZ", "Z", "X", "x",
];

/// Carbon's `isoFormat()` (moment-style tokens, `[escaped]` text).
pub fn iso_format(date: &ZonedDateTime, format: &str) -> String {
    let mut out = String::new();
    let mut rest = format;
    let weekday = date.weekday().to_monday_zero_offset() as usize;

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

        if let Some(long) = long_format(token) {
            out.push_str(&iso_format(date, long));
            continue;
        }

        let text = match *token {
            "YYYY" => date.year().to_string(),
            "YY" => format!("{:02}", date.year() % 100),
            "MMMM" => MONTHS[date.month() as usize - 1].to_owned(),
            "MMM" => MONTHS[date.month() as usize - 1][..3].to_owned(),
            "MM" => format!("{:02}", date.month()),
            "Mo" => format!("{}{}", date.month(), ordinal_suffix(date.month())),
            "M" => date.month().to_string(),
            "DDDD" => format!("{:03}", date.day_of_year()),
            "DDD" => date.day_of_year().to_string(),
            "DD" => format!("{:02}", date.day()),
            "Do" => format!("{}{}", date.day(), ordinal_suffix(date.day())),
            "D" => date.day().to_string(),
            "dddd" => DAYS[weekday].to_owned(),
            "ddd" => DAYS[weekday][..3].to_owned(),
            "dd" => DAYS[weekday][..2].to_owned(),
            "d" => ((weekday + 1) % 7).to_string(),
            "HH" => format!("{:02}", date.hour()),
            "H" => date.hour().to_string(),
            "hh" => format!("{:02}", hour12(date.hour())),
            "h" => hour12(date.hour()).to_string(),
            "mm" => format!("{:02}", date.minute()),
            "m" => date.minute().to_string(),
            "ss" => format!("{:02}", date.second()),
            "s" => date.second().to_string(),
            "A" => (if date.hour() < 12 { "AM" } else { "PM" }).to_owned(),
            "a" => (if date.hour() < 12 { "am" } else { "pm" }).to_owned(),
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

/// Carbon's `diffForHumans()` against `now`: the largest whole unit, `… ago` or `… from now`.
pub fn diff_for_humans(date: &ZonedDateTime, now: Timestamp) -> String {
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
    let plural = if count.abs() == 1 { "" } else { "s" };

    if past { format!("{} {unit}{plural} ago", count.abs()) } else { format!("{} {unit}{plural} from now", count.abs()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_like_carbon() {
        let now: Timestamp = "2026-12-08T12:00:00Z".parse().unwrap_or_else(|_| Timestamp::UNIX_EPOCH);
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
