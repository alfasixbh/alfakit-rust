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

/// Reads `text` in a PHP date format (`d/m/Y`, `d/m/Y H:i`), as Carbon's
/// `createFromFormat('!'.$format)` does: the whole text, each letter in its place, a day that
/// the month has. Supported letters: `Y y m n d j H G h g i s A a`; `\` escapes the next
/// character; any other character must match itself. `None` for anything else.
pub fn parse_in(text: &str, format: &str) -> Option<Moment> {
    let text = text.trim();
    let mut rest = text;
    let (mut year, mut month, mut day, mut hour, mut minute, mut second) = (1970_i32, 1_u32, 1_u32, 0_u32, 0_u32, 0_u32);
    let mut meridiem: Option<bool> = None;
    let mut twelve_hour = false;
    let mut letters = format.chars();

    // Up to `max` digits (at least `min`).
    fn digits(rest: &mut &str, min: usize, max: usize) -> Option<u32> {
        let count = rest.chars().take(max).take_while(char::is_ascii_digit).count();

        if count < min {
            return None;
        }

        let (number, tail) = rest.split_at(count);
        *rest = tail;
        number.parse().ok()
    }

    while let Some(letter) = letters.next() {
        match letter {
            'Y' => year = digits(&mut rest, 4, 4)? as i32,
            'y' => year = 2000 + digits(&mut rest, 2, 2)? as i32,
            'm' | 'n' => month = digits(&mut rest, 1, 2)?,
            'd' | 'j' => day = digits(&mut rest, 1, 2)?,
            'H' | 'G' => hour = digits(&mut rest, 1, 2)?,
            'h' | 'g' => {
                hour = digits(&mut rest, 1, 2)?;
                twelve_hour = true;
            }
            'i' => minute = digits(&mut rest, 2, 2)?,
            's' => second = digits(&mut rest, 2, 2)?,
            'A' | 'a' => {
                let marker = rest.get(..2)?.to_ascii_lowercase();
                meridiem = Some(match marker.as_str() {
                    "am" => false,
                    "pm" => true,
                    _ => return None,
                });
                rest = &rest[2..];
            }
            '\\' => {
                let literal = letters.next()?;
                rest = rest.strip_prefix(literal)?;
            }
            other if other.is_ascii_alphabetic() => return None,
            other => rest = rest.strip_prefix(other)?,
        }
    }

    if !rest.is_empty() {
        return None;
    }

    if twelve_hour {
        if !(1..=12).contains(&hour) {
            return None;
        }

        hour = match (hour, meridiem.unwrap_or(false)) {
            (12, false) => 0,
            (12, true) => 12,
            (hour, true) => hour + 12,
            (hour, false) => hour,
        };
    }

    if !(1..=12).contains(&month) || day == 0 || day > days_in(year, month) || hour > 23 || minute > 59 || second > 59 {
        return None;
    }

    Some((year, month, day, hour, minute, second))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_value_in_its_own_format() {
        assert_eq!(parse_in("05/12/2026", "d/m/Y"), Some((2026, 12, 5, 0, 0, 0)));
        assert_eq!(parse_in("25/12/2026", "d/m/Y"), Some((2026, 12, 25, 0, 0, 0)));
        assert_eq!(parse_in("5/1/2026 9:05", "j/n/Y G:i"), Some((2026, 1, 5, 9, 5, 0)));
        assert_eq!(parse_in("05.12.2026 01:30 pm", "d.m.Y h:i a"), Some((2026, 12, 5, 13, 30, 0)));
        assert_eq!(parse_in("2026-12-05", "Y-m-d"), Some((2026, 12, 5, 0, 0, 0)));
        assert_eq!(parse_in("31/02/2026", "d/m/Y"), None);
        assert_eq!(parse_in("2026-12-05", "d/m/Y"), None);
        assert_eq!(parse_in("05/12/2026 10:00", "d/m/Y"), None);
        assert_eq!(parse_in("05/12/2026", "D, d M Y"), None);
    }
}
