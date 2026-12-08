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

/// Formats with a Carbon `isoFormat()` pattern ([`crate::format::date::iso_format`]).
pub fn iso_date(date: &ZonedDateTime, format: &str) -> String {
    crate::format::date::iso_format(date, format)
}

/// "3 days ago", "2 weeks from now", as Carbon's `diffForHumans()` (relative to now).
pub fn since(moment: Timestamp, now: Timestamp) -> String {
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

    let plural = if count == 1 { "" } else { "s" };

    if future { format!("{count} {unit}{plural} from now") } else { format!("{count} {unit}{plural} ago") }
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

/// Markdown as sanitised HTML: paragraphs, headings, lists, `**strong**`, `*em*`,
/// `` `code` ``, `[links](url)` and line breaks. Raw HTML in the text is escaped.
pub fn markdown(text: &str) -> String {
    let mut html = String::new();
    let mut paragraph: Vec<String> = Vec::new();
    let mut list: Option<(&'static str, Vec<String>)> = None;

    let flush_paragraph = |paragraph: &mut Vec<String>, html: &mut String| {
        if !paragraph.is_empty() {
            html.push_str(&format!("<p>{}</p>\n", paragraph.iter().map(|line| inline(line)).collect::<Vec<_>>().join("\n")));
            paragraph.clear();
        }
    };
    let flush_list = |list: &mut Option<(&'static str, Vec<String>)>, html: &mut String| {
        if let Some((tag, items)) = list.take() {
            html.push_str(&format!("<{tag}>\n"));
            for item in items {
                html.push_str(&format!("<li>{}</li>\n", inline(&item)));
            }
            html.push_str(&format!("</{tag}>\n"));
        }
    };

    for line in text.lines() {
        let trimmed = line.trim();

        if trimmed.is_empty() {
            flush_paragraph(&mut paragraph, &mut html);
            flush_list(&mut list, &mut html);
            continue;
        }

        let hashes = trimmed.chars().take_while(|character| *character == '#').count();

        if (1..=6).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
            flush_paragraph(&mut paragraph, &mut html);
            flush_list(&mut list, &mut html);
            html.push_str(&format!("<h{hashes}>{}</h{hashes}>\n", inline(trimmed[hashes..].trim())));
            continue;
        }

        let bullet = ["- ", "* ", "+ "].iter().find_map(|marker| trimmed.strip_prefix(marker));
        let numbered = trimmed.split_once(". ").filter(|(number, _)| !number.is_empty() && number.chars().all(|character| character.is_ascii_digit())).map(|(_, item)| item);

        if let Some(item) = bullet.map(|item| ("ul", item)).or(numbered.map(|item| ("ol", item))) {
            flush_paragraph(&mut paragraph, &mut html);

            match &mut list {
                Some((tag, items)) if *tag == item.0 => items.push(item.1.to_owned()),
                _ => {
                    flush_list(&mut list, &mut html);
                    list = Some((item.0, vec![item.1.to_owned()]));
                }
            }

            continue;
        }

        flush_list(&mut list, &mut html);
        paragraph.push(trimmed.to_owned());
    }

    flush_paragraph(&mut paragraph, &mut html);
    flush_list(&mut list, &mut html);

    html
}

/// Inline Markdown of one line (escaped first).
fn inline(text: &str) -> String {
    let escaped = escape(text);
    let mut out = String::new();
    let mut rest = escaped.as_str();

    'scan: while !rest.is_empty() {
        if let Some(stripped) = rest.strip_prefix('`')
            && let Some(end) = stripped.find('`')
        {
            out.push_str(&format!("<code>{}</code>", &stripped[..end]));
            rest = &stripped[end + 1..];
            continue;
        }

        for (marker, tag) in [("**", "strong"), ("__", "strong"), ("*", "em"), ("_", "em")] {
            if let Some(stripped) = rest.strip_prefix(marker)
                && let Some(end) = stripped.find(marker)
                && end > 0
            {
                out.push_str(&format!("<{tag}>{}</{tag}>", inline_plain(&stripped[..end])));
                rest = &stripped[end + marker.len()..];
                continue 'scan;
            }
        }

        if let Some(stripped) = rest.strip_prefix('[')
            && let Some(close) = stripped.find("](")
            && let Some(end) = stripped[close + 2..].find(')')
        {
            let label = &stripped[..close];
            let url = &stripped[close + 2..close + 2 + end];

            if crate::tables::support::safe_url(url).is_some() {
                out.push_str(&format!("<a href=\"{url}\">{}</a>", inline_plain(label)));
            } else {
                out.push_str(label);
            }

            rest = &stripped[close + 2 + end + 1..];
            continue;
        }

        let mut characters = rest.chars();

        if let Some(character) = characters.next() {
            out.push(character);
        }

        rest = characters.as_str();
    }

    out
}

/// Emphasis inside emphasis or a link label: one more pass of the inline rules on escaped text.
fn inline_plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;

    while !rest.is_empty() {
        let mut matched = false;

        for (marker, tag) in [("**", "strong"), ("*", "em")] {
            if let Some(stripped) = rest.strip_prefix(marker)
                && let Some(end) = stripped.find(marker)
                && end > 0
            {
                out.push_str(&format!("<{tag}>{}</{tag}>", &stripped[..end]));
                rest = &stripped[end + marker.len()..];
                matched = true;
                break;
            }
        }

        if !matched {
            let mut characters = rest.chars();

            if let Some(character) = characters.next() {
                out.push(character);
            }

            rest = characters.as_str();
        }
    }

    out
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
    }
}
