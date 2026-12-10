//! Display formatting of cell values. Dates, numbers, money, limits, escaping and sanitising are
//! the crate's shared [`crate::format`] and [`crate::html`] (the same as infolist entries);
//! what only tables use (parsing stored dates, "3 days ago", Markdown) lives here.

use laravel::time::{Timestamp, ZonedDateTime, civil, tz::TimeZone};

// ---------------------------------------------------------------- dates

/// A stored date (`2026-01-05 10:00:00`, `2026-01-05`, RFC 3339) in the application's
/// timezone (UTC), as a moment.
pub fn parse_date(text: &str) -> Option<Timestamp> {
    let text = text.trim();

    if let Ok(timestamp) = text.parse::<Timestamp>() {
        return Some(timestamp);
    }

    if let Ok(datetime) = text.parse::<civil::DateTime>() {
        return datetime.to_zoned_datetime(TimeZone::UTC).ok().map(|zoned| zoned.timestamp());
    }

    if let Ok(date) = text.parse::<civil::Date>() {
        return date.to_zoned_datetime(TimeZone::UTC).ok().map(|zoned| zoned.timestamp());
    }

    None
}

/// The moment in a timezone (`UTC`, `Asia/Karachi`); an unknown name is UTC.
pub fn in_timezone(moment: Timestamp, timezone: &str) -> ZonedDateTime {
    let zone = TimeZone::get(timezone).unwrap_or(TimeZone::UTC);

    moment.to_zoned_datetime(zone)
}

/// Formats with a PHP `date()` pattern ([`crate::format::date::php_format`]).
pub fn php_date(date: &ZonedDateTime, format: &str) -> String {
    crate::format::date::php_format(date, format)
}

/// Formats with a PHP `date()` pattern in a language, as Carbon's `translatedFormat()`
/// ([`crate::format::date::translated_format`]).
pub fn php_date_in(date: &ZonedDateTime, format: &str, locale: &str) -> String {
    crate::format::date::translated_format(date, format, locale)
}

/// Formats with a Carbon `isoFormat()` pattern ([`crate::format::date::iso_format`]).
pub fn iso_date(date: &ZonedDateTime, format: &str) -> String {
    crate::format::date::iso_format(date, format)
}

/// Formats with a Carbon `isoFormat()` pattern in a language
/// ([`crate::format::date::iso_format_in`]).
pub fn iso_date_in(date: &ZonedDateTime, format: &str, locale: &str) -> String {
    crate::format::date::iso_format_in(date, format, locale)
}

/// "3 days ago", "2 weeks from now", as Carbon's `diffForHumans()` (relative to now).
pub fn since(moment: Timestamp, now: Timestamp) -> String {
    since_in(moment, now, crate::i18n::FALLBACK)
}

/// [`since`] in a language (`ar`: `منذ 3 أيام`).
pub fn since_in(moment: Timestamp, now: Timestamp, locale: &str) -> String {
    let seconds = now.as_second() - moment.as_second();
    let future = seconds < 0;
    let seconds = seconds.abs();
    let days = seconds / 86_400;

    let (count, unit) = if days >= 365 {
        (days / 365, "year")
    } else if days >= 30 {
        (days / 30, "month")
    } else if days >= 7 {
        (days / 7, "week")
    } else if days >= 1 {
        (days, "day")
    } else if seconds >= 3600 {
        (seconds / 3600, "hour")
    } else if seconds >= 60 {
        (seconds / 60, "minute")
    } else {
        (seconds.max(1), "second")
    };

    crate::format::date::relative(count, unit, future, locale)
}

// ---------------------------------------------------------------- numbers

/// `1234.5` with exactly `places` decimals, grouped: `1,234.50`
/// ([`crate::format::number::number_format`]).
pub fn number_format(number: f64, places: usize, decimal: &str, group: &str) -> String {
    crate::format::number::number_format(number, places, decimal, group)
}

/// A number in a locale: fixed `places`, or at most `max_places` (3 by default, like ICU)
/// without trailing zeros ([`crate::format::number::format_number`]).
pub fn format_number(number: f64, places: Option<usize>, max_places: Option<usize>, locale: &str) -> String {
    crate::format::number::format_number(number, places, max_places, crate::format::LocaleData::get(locale))
}

/// The divisor of an amount in minor units (100 for cents, 1 for yen, 1000 for fils).
pub fn minor_unit_divisor(code: &str) -> f64 {
    10_f64.powi(i32::try_from(crate::format::number::currency_decimals(code)).unwrap_or(2))
}

/// Money in a locale: `$1,234.50`, `1.234,50 €`; `places` overrides the currency's decimals
/// ([`crate::format::number::format_currency`]).
pub fn format_money(amount: f64, code: &str, locale: &str, places: Option<usize>) -> String {
    crate::format::number::format_currency(amount, code, places, crate::format::LocaleData::get(locale))
}

// ---------------------------------------------------------------- text

/// Laravel's `Str::limit` ([`crate::format::limit`]).
pub fn limit(text: &str, limit: usize, end: &str) -> String {
    crate::format::limit(text, limit, end)
}

/// Laravel's `Str::words` ([`crate::format::words`]).
pub fn words(text: &str, words: usize, end: &str) -> String {
    crate::format::words(text, words, end)
}

/// Escapes text for HTML ([`crate::html::escape`]).
pub fn escape(text: &str) -> String {
    crate::html::escape(text)
}

/// Decodes HTML entities ([`crate::html::decode_entities`]).
pub fn decode_entities(text: &str) -> String {
    crate::html::decode_entities(text)
}

/// Markdown as sanitised HTML ([`crate::html::markdown`]).
pub fn markdown(text: &str) -> String {
    crate::html::markdown(text)
}

/// Keeps safe HTML only ([`crate::html::sanitize`]).
pub fn sanitize_html(html: &str) -> String {
    crate::html::sanitize(html)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(format_number(6172.8390, None, None, "en"), "6,172.839");
        assert_eq!(format_number(1234.5, Some(2), None, "en"), "1,234.50");
        assert_eq!(number_format(6172.839, 2, ",", "."), "6.172,84");
        assert_eq!(format_money(5.0, "USD", "en", None), "$5.00");
        assert_eq!(format_money(0.05, "EUR", "de", Some(3)), "0,050\u{a0}€");
        assert_eq!(format_money(5.0, "JPY", "en", None), "¥5");
    }

    #[test]
    fn text() {
        assert_eq!(limit("First **post**", 5, "…"), "First…");
        assert_eq!(limit("alpha", 3, "..."), "alp...");
        assert_eq!(words("one two three", 2, "…"), "one two…");
        assert_eq!(words("one two", 2, "…"), "one two");
        assert_eq!(markdown("First **post**"), "<p>First <strong>post</strong></p>\n");
        assert_eq!(sanitize_html("<b>bold</b><script>x()</script>"), "<b>bold</b>");
        assert_eq!(sanitize_html("<a href=\"javascript:x\" onclick=\"y\">z</a>"), "<a rel=\"noopener noreferrer nofollow\">z</a>");
    }

    #[test]
    fn dates() {
        let moment = parse_date("2026-01-05 10:00:00").expect("date");
        let date = in_timezone(moment, "UTC");

        assert_eq!(php_date(&date, "M j, Y H:i"), "Jan 5, 2026 10:00");
        assert_eq!(php_date(&in_timezone(moment, "Asia/Karachi"), "d/m/Y H:i"), "05/01/2026 15:00");
        assert_eq!(iso_date(&date, "L"), "01/05/2026");
        assert_eq!(iso_date(&date, "LLLL"), "Monday, January 5, 2026 10:00 AM");
        assert_eq!(iso_date(&date, "LT"), "10:00 AM");

        let now = parse_date("2026-01-15 12:00:00").expect("now");
        assert_eq!(since(moment, now), "1 week ago");
        assert_eq!(since(parse_date("2026-02-01 09:00:00").expect("date"), now), "2 weeks from now");
        assert_eq!(since(parse_date("2026-01-10 08:30:00").expect("date"), now), "5 days ago");
        assert_eq!(since_in(moment, now, "ar"), "منذ أسبوع");
        assert_eq!(php_date_in(&date, "M j, Y", "ar"), "يناير 5, 2026");
        assert_eq!(iso_date_in(&date, "LL", "de"), "5. Januar 2026");
    }
}
