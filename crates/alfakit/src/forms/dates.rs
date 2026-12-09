//! Date and time text as the pickers send it and databases store it: `2026-01-10`,
//! `2026-01-10 09:30:00`, `2026-01-10T09:30`, `09:30[:00]`.

/// A parsed date/time, comparable: (year, month, day, hour, minute, second).
pub type Moment = (i32, u32, u32, u32, u32, u32);

fn number(text: &str, digits: usize) -> Option<u32> {
    (text.len() == digits && text.chars().all(|c| c.is_ascii_digit())).then(|| text.parse().ok()).flatten()
}

fn days_in(year: i32, month: u32) -> u32 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn date(text: &str) -> Option<(i32, u32, u32)> {
    let mut parts = text.split('-');
    let year = number(parts.next()?, 4)? as i32;
    let month = number(parts.next()?, 2)?;
    let day = number(parts.next()?, 2)?;

    if parts.next().is_some() || !(1..=12).contains(&month) || day == 0 || day > days_in(year, month) {
        return None;
    }

    Some((year, month, day))
}

/// `HH:MM[:SS]` (a trailing `.000000Z` or offset is ignored).
pub fn time(text: &str) -> Option<(u32, u32, u32)> {
    let text = text.split(['.', 'Z', '+']).next()?;
    let mut parts = text.split(':');
    let hour = number(parts.next()?, 2)?;
    let minute = number(parts.next()?, 2)?;
    let second = match parts.next() {
        Some(second) => number(second, 2)?,
        None => 0,
    };

    if parts.next().is_some() || hour > 23 || minute > 59 || second > 59 {
        return None;
    }

    Some((hour, minute, second))
}

/// Parses a date, a date and time, or a time (on day zero).
pub fn parse(text: &str) -> Option<Moment> {
    let text = text.trim();

    if let Some((day, clock)) = text.split_once([' ', 'T']) {
        let (year, month, day) = date(day)?;
        let (hour, minute, second) = time(clock)?;

        return Some((year, month, day, hour, minute, second));
    }

    if let Some((year, month, day)) = date(text) {
        return Some((year, month, day, 0, 0, 0));
    }

    time(text).map(|(hour, minute, second)| (0, 0, 0, hour, minute, second))
}

/// Formats a moment with PHP date letters (`Y-m-d H:i:s`).
pub fn format(moment: Moment, pattern: &str) -> String {
    let (year, month, day, hour, minute, second) = moment;
    let mut out = String::new();

    for character in pattern.chars() {
        match character {
            'Y' => out.push_str(&format!("{year:04}")),
            'm' => out.push_str(&format!("{month:02}")),
            'd' => out.push_str(&format!("{day:02}")),
            'H' => out.push_str(&format!("{hour:02}")),
            'i' => out.push_str(&format!("{minute:02}")),
            's' => out.push_str(&format!("{second:02}")),
            'n' => out.push_str(&month.to_string()),
            'j' => out.push_str(&day.to_string()),
            other => out.push(other),
        }
    }

    out
}
