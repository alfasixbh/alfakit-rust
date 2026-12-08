//! Display formatting of cell values: dates (PHP `date()` and Carbon `isoFormat()` patterns,
//! "3 days ago"), numbers and money in a locale, character and word limits, Markdown and HTML.
//!
//! Locales: number and money formatting know `en` (the default), `de`, `fr`, `es`, `it`, `nl`
//! and `pt`; other locales format like `en`.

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

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

fn month_name(date: &ZonedDateTime) -> &'static str {
    MONTHS[(date.month() - 1) as usize]
}

fn day_name(date: &ZonedDateTime) -> &'static str {
    DAYS[date.weekday().to_monday_zero_offset() as usize]
}

fn hour12(date: &ZonedDateTime) -> i8 {
    match date.hour() % 12 {
        0 => 12,
        hour => hour,
    }
}

/// Formats with a PHP `date()` pattern (`M j, Y H:i`).
pub fn php_date(date: &ZonedDateTime, format: &str) -> String {
    let mut out = String::new();
    let mut characters = format.chars();

    while let Some(character) = characters.next() {
        match character {
            'd' => out.push_str(&format!("{:02}", date.day())),
            'D' => out.push_str(&day_name(date)[..3]),
            'j' => out.push_str(&date.day().to_string()),
            'l' => out.push_str(day_name(date)),
            'N' => out.push_str(&date.weekday().to_monday_one_offset().to_string()),
            'w' => out.push_str(&date.weekday().to_sunday_zero_offset().to_string()),
            'S' => out.push_str(match date.day() {
                1 | 21 | 31 => "st",
                2 | 22 => "nd",
                3 | 23 => "rd",
                _ => "th",
            }),
            'z' => out.push_str(&(date.day_of_year() - 1).to_string()),
            'F' => out.push_str(month_name(date)),
            'M' => out.push_str(&month_name(date)[..3]),
            'm' => out.push_str(&format!("{:02}", date.month())),
            'n' => out.push_str(&date.month().to_string()),
            't' => out.push_str(&date.days_in_month().to_string()),
            'L' => out.push(if date.in_leap_year() { '1' } else { '0' }),
            'Y' | 'o' => out.push_str(&date.year().to_string()),
            'y' => out.push_str(&format!("{:02}", date.year() % 100)),
            'a' => out.push_str(if date.hour() < 12 { "am" } else { "pm" }),
            'A' => out.push_str(if date.hour() < 12 { "AM" } else { "PM" }),
            'g' => out.push_str(&hour12(date).to_string()),
            'G' => out.push_str(&date.hour().to_string()),
            'h' => out.push_str(&format!("{:02}", hour12(date))),
            'H' => out.push_str(&format!("{:02}", date.hour())),
            'i' => out.push_str(&format!("{:02}", date.minute())),
            's' => out.push_str(&format!("{:02}", date.second())),
            'u' => out.push_str(&format!("{:06}", date.subsec_nanosecond() / 1000)),
            'v' => out.push_str(&format!("{:03}", date.millisecond())),
            'e' => out.push_str(date.time_zone().iana_name().unwrap_or("UTC")),
            'T' => out.push_str(&offset(date, true)),
            'P' => out.push_str(&offset(date, true)),
            'O' => out.push_str(&offset(date, false)),
            'U' => out.push_str(&date.timestamp().as_second().to_string()),
            'c' => out.push_str(&php_date(date, "Y-m-d\\TH:i:sP")),
            '\\' => {
                if let Some(escaped) = characters.next() {
                    out.push(escaped);
                }
            }
            other => out.push(other),
        }
    }

    out
}

fn offset(date: &ZonedDateTime, colon: bool) -> String {
    let seconds = date.offset().seconds();
    let sign = if seconds < 0 { '-' } else { '+' };
    let seconds = seconds.abs();

    if colon { format!("{sign}{:02}:{:02}", seconds / 3600, seconds % 3600 / 60) } else { format!("{sign}{:02}{:02}", seconds / 3600, seconds % 3600 / 60) }
}

/// Formats with a Carbon `isoFormat()` pattern in English: the localized tokens `LT`, `LTS`,
/// `L`, `LL`, `LLL`, `LLLL` (and lower-case short forms) and the common tokens (`YYYY`,
/// `MMMM`, `DD`, `dddd`, `HH`, `h`, `mm`, `A`, …). Text in `[brackets]` is literal.
pub fn iso_date(date: &ZonedDateTime, format: &str) -> String {
    let expanded = match format {
        "LT" => "h:mm A",
        "LTS" => "h:mm:ss A",
        "L" => "MM/DD/YYYY",
        "l" => "M/D/YYYY",
        "LL" => "MMMM D, YYYY",
        "ll" => "MMM D, YYYY",
        "LLL" => "MMMM D, YYYY h:mm A",
        "lll" => "MMM D, YYYY h:mm A",
        "LLLL" => "dddd, MMMM D, YYYY h:mm A",
        "llll" => "ddd, MMM D, YYYY h:mm A",
        other => other,
    };

    const TOKENS: [&str; 27] = [
        "YYYY", "YY", "MMMM", "MMM", "MM", "Mo", "M", "DDDD", "DD", "Do", "D", "dddd", "ddd", "dd", "d", "HH", "H", "hh", "h", "mm", "m", "ss", "s", "A", "a", "ZZ", "Z",
    ];

    let mut out = String::new();
    let mut rest = expanded;

    while !rest.is_empty() {
        if let Some(stripped) = rest.strip_prefix('[') {
            let end = stripped.find(']').unwrap_or(stripped.len());
            out.push_str(&stripped[..end]);
            rest = stripped.get(end + 1..).unwrap_or("");
            continue;
        }

        if let Some(token) = TOKENS.iter().find(|token| rest.starts_with(**token)) {
            out.push_str(&match *token {
                "YYYY" => date.year().to_string(),
                "YY" => format!("{:02}", date.year() % 100),
                "MMMM" => month_name(date).to_owned(),
                "MMM" => month_name(date)[..3].to_owned(),
                "MM" => format!("{:02}", date.month()),
                "Mo" => ordinal(i64::from(date.month())),
                "M" => date.month().to_string(),
                "DDDD" => format!("{:03}", date.day_of_year()),
                "DD" => format!("{:02}", date.day()),
                "Do" => ordinal(i64::from(date.day())),
                "D" => date.day().to_string(),
                "dddd" => day_name(date).to_owned(),
                "ddd" => day_name(date)[..3].to_owned(),
                "dd" => day_name(date)[..2].to_owned(),
                "d" => date.weekday().to_sunday_zero_offset().to_string(),
                "HH" => format!("{:02}", date.hour()),
                "H" => date.hour().to_string(),
                "hh" => format!("{:02}", hour12(date)),
                "h" => hour12(date).to_string(),
                "mm" => format!("{:02}", date.minute()),
                "m" => date.minute().to_string(),
                "ss" => format!("{:02}", date.second()),
                "s" => date.second().to_string(),
                "A" => (if date.hour() < 12 { "AM" } else { "PM" }).to_owned(),
                "a" => (if date.hour() < 12 { "am" } else { "pm" }).to_owned(),
                "ZZ" => offset(date, false),
                _ => offset(date, true),
            });
            rest = &rest[token.len()..];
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

fn ordinal(number: i64) -> String {
    let suffix = match (number % 10, number % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };

    format!("{number}{suffix}")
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

/// How a locale writes numbers.
#[derive(Clone, Copy, Debug)]
struct NumberStyle {
    decimal: &'static str,
    group: &'static str,
    /// Money symbol after the number (`1,50 €`).
    symbol_after: bool,
}

fn style(locale: &str) -> NumberStyle {
    let language = locale.split(['-', '_']).next().unwrap_or("en").to_ascii_lowercase();

    match language.as_str() {
        "de" | "es" | "it" | "nl" | "pt" | "id" | "tr" | "da" => NumberStyle { decimal: ",", group: ".", symbol_after: true },
        "fr" | "nb" | "no" | "sv" | "fi" | "pl" | "cs" | "ru" | "uk" => NumberStyle { decimal: ",", group: "\u{202f}", symbol_after: true },
        _ => NumberStyle { decimal: ".", group: ",", symbol_after: false },
    }
}

/// `1234.5` with exactly `places` decimals, grouped: `1,234.50`.
pub fn number_format(number: f64, places: usize, decimal: &str, group: &str) -> String {
    let rounded = round_half_up(number, places);
    let negative = rounded < 0.0;
    let text = format!("{:.*}", places, rounded.abs());
    let (integer, fraction) = text.split_once('.').map_or((text.as_str(), ""), |(integer, fraction)| (integer, fraction));
    let mut grouped = String::new();

    for (index, digit) in integer.chars().enumerate() {
        if index > 0 && (integer.len() - index) % 3 == 0 {
            grouped.push_str(group);
        }

        grouped.push(digit);
    }

    let mut out = String::new();

    if negative && rounded != 0.0 {
        out.push('-');
    }

    out.push_str(&grouped);

    if !fraction.is_empty() {
        out.push_str(decimal);
        out.push_str(fraction);
    }

    out
}

fn round_half_up(number: f64, places: usize) -> f64 {
    let factor = 10_f64.powi(places as i32);
    let scaled = number * factor;
    // Nudge by a tiny epsilon so 1.005 rounds like a decimal would.
    let rounded = (scaled.abs() + 1e-9).round().copysign(scaled);

    rounded / factor
}

/// A number in a locale: fixed `places`, or at most `max_places` (3 by default, like ICU)
/// without trailing zeros.
pub fn format_number(number: f64, places: Option<usize>, max_places: Option<usize>, locale: &str) -> String {
    let style = style(locale);

    match places {
        Some(places) if max_places.is_none() => number_format(number, places, style.decimal, style.group),
        _ => {
            let max = max_places.unwrap_or(3);
            let min = places.unwrap_or(0).min(max);
            let mut text = number_format(number, max, style.decimal, style.group);

            if max > min && text.contains(style.decimal) {
                let keep = text.len() - (max - min);
                while text.len() > keep && text.ends_with('0') {
                    text.pop();
                }

                if text.ends_with(style.decimal) {
                    text.truncate(text.len() - style.decimal.len());
                }
            }

            text
        }
    }
}

/// `(symbol, decimals)` of a currency code.
fn currency(code: &str) -> (String, usize) {
    let (symbol, decimals) = match code {
        "USD" => ("$", 2),
        "EUR" => ("€", 2),
        "GBP" => ("£", 2),
        "JPY" => ("¥", 0),
        "CNY" => ("CN¥", 2),
        "INR" => ("₹", 2),
        "PKR" => ("Rs", 2),
        "AED" => ("AED", 2),
        "SAR" => ("SAR", 2),
        "KWD" | "BHD" | "OMR" | "JOD" | "TND" => (code, 3),
        "CAD" => ("CA$", 2),
        "AUD" => ("A$", 2),
        "CHF" => ("CHF", 2),
        "KRW" => ("₩", 0),
        "BRL" => ("R$", 2),
        "MXN" => ("MX$", 2),
        "TRY" => ("TRY", 2),
        _ => (code, 2),
    };

    (symbol.to_owned(), decimals)
}

/// The divisor of an amount in minor units (100 for cents, 1 for yen, 1000 for fils).
pub fn minor_unit_divisor(code: &str) -> f64 {
    10_f64.powi(currency(code).1 as i32)
}

/// Money in a locale: `$1,234.50`, `1.234,50 €`; `places` overrides the currency's decimals.
pub fn format_money(amount: f64, code: &str, locale: &str, places: Option<usize>) -> String {
    let style = style(locale);
    let (mut symbol, decimals) = currency(code);

    // Outside its home locale a dollar keeps its country prefix.
    if code == "USD" && !locale.starts_with("en") {
        symbol = "$".into();
    }

    let number = number_format(amount.abs(), places.unwrap_or(decimals), style.decimal, style.group);
    let sign = if amount < 0.0 && number.chars().any(|character| character.is_ascii_digit() && character != '0') { "-" } else { "" };

    if style.symbol_after { format!("{sign}{number}\u{a0}{symbol}") } else { format!("{sign}{symbol}{number}") }
}

// ---------------------------------------------------------------- text

/// Laravel's `Str::limit`: at most `limit` characters, trailing space trimmed, then `end`.
pub fn limit(text: &str, limit: usize, end: &str) -> String {
    if text.chars().count() <= limit {
        return text.to_owned();
    }

    let cut: String = text.chars().take(limit).collect();

    format!("{}{end}", cut.trim_end())
}

/// Laravel's `Str::words`: the first `words` words, then `end` when some were cut.
pub fn words(text: &str, words: usize, end: &str) -> String {
    let mut count = 0;
    let mut in_word = false;
    let mut cut_at = None;
    let leading = text.len() - text.trim_start().len();

    for (index, character) in text.char_indices().skip_while(|(index, _)| *index < leading) {
        if character.is_whitespace() {
            in_word = false;
        } else if !in_word {
            if count == words {
                cut_at = Some(index);
                break;
            }

            in_word = true;
            count += 1;
        }
    }

    match cut_at {
        Some(index) if words > 0 => format!("{}{end}", text[..index].trim_end()),
        Some(_) => end.to_owned(),
        None => text.to_owned(),
    }
}

/// Escapes text for HTML.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());

    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#039;"),
            other => out.push(other),
        }
    }

    out
}

/// Decodes the HTML entities a browser would before reading a URL (`&colon;`, `&#58;`).
pub fn decode_entities(text: &str) -> String {
    let mut out = text.to_owned();

    for _ in 0..3 {
        let decoded = decode_once(&out);

        if decoded == out {
            break;
        }

        out = decoded;
    }

    out
}

fn decode_once(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;

    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        let tail = &rest[start + 1..];
        let end = tail.find(';').filter(|end| *end <= 10);

        let decoded = end.and_then(|end| {
            let entity = &tail[..end];
            let character = match entity {
                "colon" => Some(':'),
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "Tab" => Some('\t'),
                "NewLine" => Some('\n'),
                _ => entity
                    .strip_prefix("#x")
                    .or_else(|| entity.strip_prefix("#X"))
                    .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                    .or_else(|| entity.strip_prefix('#').and_then(|decimal| decimal.parse::<u32>().ok()))
                    .and_then(char::from_u32),
            }?;

            Some((character, end))
        });

        match decoded {
            Some((character, end)) => {
                out.push(character);
                rest = &tail[end + 1..];
            }
            None => {
                out.push('&');
                rest = tail;
            }
        }
    }

    out.push_str(rest);
    out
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

/// Removes what makes HTML unsafe: `script`, `style`, `iframe`, `object` and `embed` elements
/// (with their content), event-handler attributes (`onclick`) and `javascript:` URLs.
pub fn sanitize_html(html: &str) -> String {
    let mut out = html.to_owned();

    for tag in ["script", "style", "iframe", "object", "embed", "template"] {
        loop {
            let lower = out.to_ascii_lowercase();
            let Some(start) = lower.find(&format!("<{tag}")) else { break };
            let close = format!("</{tag}>");
            let end = lower[start..].find(&close).map(|end| start + end + close.len()).or_else(|| lower[start..].find('>').map(|end| start + end + 1)).unwrap_or(out.len());

            out.replace_range(start..end, "");
        }
    }

    let mut cleaned = String::with_capacity(out.len());
    let mut rest = out.as_str();

    while let Some(open) = rest.find('<') {
        cleaned.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('>') else {
            cleaned.push_str(&escape(&rest[open..]));
            rest = "";
            break;
        };
        cleaned.push_str(&clean_tag(&rest[open..open + close + 1]));
        rest = &rest[open + close + 1..];
    }

    cleaned.push_str(rest);
    cleaned
}

/// A tag without event handlers and unsafe URLs.
fn clean_tag(tag: &str) -> String {
    let inner = &tag[1..tag.len() - 1];

    if inner.starts_with('/') || inner.starts_with('!') {
        return tag.to_owned();
    }

    let mut parts = inner.splitn(2, char::is_whitespace);
    let name = parts.next().unwrap_or_default();
    let attributes = parts.next().unwrap_or_default();
    let mut kept = Vec::new();
    let mut rest = attributes.trim();

    while !rest.is_empty() {
        let name_end = rest.find(|character: char| character == '=' || character.is_whitespace() || character == '/').unwrap_or(rest.len());
        let attribute = &rest[..name_end];
        rest = rest[name_end..].trim_start();
        let mut value = None;

        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();

            if let Some(quote) = after.chars().next().filter(|character| *character == '"' || *character == '\'') {
                let end = after[1..].find(quote).map_or(after.len(), |end| end + 1);
                value = Some(after[1..end].to_owned());
                rest = after.get(end + 1..).unwrap_or("").trim_start();
            } else {
                let end = after.find(char::is_whitespace).unwrap_or(after.len());
                value = Some(after[..end].to_owned());
                rest = after[end..].trim_start();
            }
        } else if let Some(after) = rest.strip_prefix('/') {
            rest = after.trim_start();
        }

        let lower = attribute.to_ascii_lowercase();

        if lower.is_empty() || lower.starts_with("on") {
            continue;
        }

        if matches!(lower.as_str(), "href" | "src" | "action" | "formaction" | "xlink:href") && value.as_deref().and_then(crate::tables::support::safe_url).is_none() {
            continue;
        }

        kept.push(match value {
            Some(value) => format!("{attribute}=\"{}\"", value.replace('"', "&quot;")),
            None => attribute.to_owned(),
        });
    }

    let self_closing = inner.trim_end().ends_with('/');

    if kept.is_empty() {
        format!("<{name}{}>", if self_closing { " /" } else { "" })
    } else {
        format!("<{name} {}{}>", kept.join(" "), if self_closing { " /" } else { "" })
    }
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
        assert_eq!(sanitize_html("<a href=\"javascript:x\" onclick=\"y\">z</a>"), "<a>z</a>");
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
