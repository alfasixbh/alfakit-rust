//! Numbers and money the way the PHP package formats them with ICU (`NumberFormat`,
//! `Currency`): half-even rounding of the number's shortest decimal form, the locale's
//! separators and grouping, the currency's symbol and decimals.

use super::locale::LocaleData;

/// A number as decimal digits: integer part, fraction part, sign.
struct Digits {
    negative: bool,
    integer: String,
    fraction: String,
}

impl Digits {
    /// The shortest decimal form of the number (what ICU formats from a double).
    fn of(number: f64) -> Self {
        let text = format!("{}", number.abs());
        let (integer, fraction) = text.split_once('.').unwrap_or((&text, ""));

        Self { negative: number.is_sign_negative() && number != 0.0, integer: integer.to_owned(), fraction: fraction.to_owned() }
    }

    /// Rounds to `places` fraction digits, half to even.
    fn round(mut self, places: usize) -> Self {
        if self.fraction.len() <= places {
            return self;
        }

        let rest = self.fraction.split_off(places);
        let mut rest = rest.chars();
        let first = rest.next().unwrap_or('0');
        let beyond = rest.any(|digit| digit != '0');
        let last = self.fraction.chars().last().or_else(|| self.integer.chars().last()).unwrap_or('0');
        let up = match first {
            '6'..='9' => true,
            '5' => beyond || (last.to_digit(10).unwrap_or(0) % 2 == 1),
            _ => false,
        };

        if up {
            let mut digits: Vec<u8> = format!("{}{}", self.integer, self.fraction).into_bytes();
            let mut index = digits.len();

            loop {
                if index == 0 {
                    digits.insert(0, b'1');
                    break;
                }

                index -= 1;

                if digits[index] == b'9' {
                    digits[index] = b'0';
                } else {
                    digits[index] += 1;
                    break;
                }
            }

            let split = digits.len() - self.fraction.len();
            let text = String::from_utf8(digits).unwrap_or_default();
            self.integer = text[..split].to_owned();
            self.fraction = text[split..].to_owned();
        }

        self
    }

    fn is_zero(&self) -> bool {
        self.integer.chars().chain(self.fraction.chars()).all(|digit| digit == '0')
    }
}

/// Groups an integer's digits: thousands, or the Indian 3-then-2 grouping.
fn group(integer: &str, separator: &str, indian: bool) -> String {
    let digits: Vec<char> = integer.chars().collect();
    let mut groups: Vec<String> = Vec::new();
    let mut end = digits.len();
    let mut size = 3;

    while end > size {
        groups.push(digits[end - size..end].iter().collect());
        end -= size;

        if indian {
            size = 2;
        }
    }

    groups.push(digits[..end].iter().collect());
    groups.reverse();
    groups.join(separator)
}

/// The digits of a number with between `min` and `max` fraction digits, in a locale's
/// separators, and whether it is negative (negative zero is zero).
fn digits(number: f64, min: usize, max: usize, locale: &LocaleData) -> (bool, String) {
    let mut digits = Digits::of(number).round(max);

    while digits.fraction.len() > min && digits.fraction.ends_with('0') {
        digits.fraction.pop();
    }

    while digits.fraction.len() < min {
        digits.fraction.push('0');
    }

    let negative = digits.negative && !digits.is_zero();
    let integer = if digits.integer.is_empty() { "0".to_owned() } else { digits.integer.clone() };
    let mut text = group(&integer, locale.group, locale.indian_grouping);

    if !digits.fraction.is_empty() {
        text.push_str(locale.decimal);
        text.push_str(&digits.fraction);
    }

    (negative, text)
}

/// `NumberFormat::format()`: up to 3 fraction digits by default; `precision` fixes them,
/// `max_precision` caps them.
pub fn format_number(number: f64, precision: Option<usize>, max_precision: Option<usize>, locale: &LocaleData) -> String {
    let (min, max) = match (precision, max_precision) {
        (_, Some(max)) => (0, max),
        (Some(precision), None) => (precision, precision),
        (None, None) => (0, 3),
    };

    let (negative, text) = digits(number, min, max, locale);

    if negative { format!("{}{text}", locale.minus) } else { text }
}

/// `NumberFormat::currency()` / `Currency::format()`: the amount in the currency's symbol and
/// decimals (or `precision`).
pub fn format_currency(number: f64, currency: &str, precision: Option<usize>, locale: &LocaleData) -> String {
    let places = precision.unwrap_or_else(|| currency_decimals(currency));
    let (negative, text) = digits(number, places, places, locale);
    let symbol = locale.currency_symbol(currency);
    let alphabetic = symbol.chars().last().is_some_and(char::is_alphabetic);
    let minus = if negative { locale.minus } else { "" };

    if locale.currency_suffix {
        format!("{minus}{text}\u{a0}{symbol}")
    } else {
        let space = if locale.currency_space || alphabetic { "\u{a0}" } else { "" };
        format!("{minus}{symbol}{space}{text}")
    }
}

/// `number_format()`: PHP's own formatting with explicit separators (rounds half away from
/// zero).
pub fn number_format(number: f64, places: usize, decimal: &str, thousands: &str) -> String {
    let factor = 10f64.powi(i32::try_from(places).unwrap_or(0));
    let rounded = (number * factor).round() / factor;
    let text = format!("{:.*}", places, rounded.abs());
    let (integer, fraction) = text.split_once('.').unwrap_or((&text, ""));
    let negative = rounded < 0.0 && rounded != 0.0;
    let mut out = String::new();

    if negative {
        out.push('-');
    }

    out.push_str(&group(integer, thousands, false));

    if places > 0 {
        out.push_str(decimal);
        out.push_str(fraction);
    }

    out
}

/// The fraction digits ICU (CLDR `currencyData`) uses for a currency: 2 unless listed.
pub fn currency_decimals(currency: &str) -> usize {
    match currency {
        "ADP" | "AFN" | "ALL" | "BIF" | "BYR" | "CLP" | "DJF" | "ESP" | "GNF" | "IQD" | "IRR" | "ISK" | "ITL" | "JPY" | "KMF" | "KPW" | "KRW" | "LAK" | "LBP" | "LUF" | "MGA" | "MGF" | "MMK"
        | "MRO" | "PYG" | "RSD" | "RWF" | "SLL" | "SOS" | "STD" | "SYP" | "TMM" | "TRL" | "UGX" | "UYI" | "VND" | "VUV" | "XAF" | "XOF" | "XPF" | "YER" | "ZMK" | "ZWD" => 0,
        "BHD" | "JOD" | "KWD" | "LYD" | "OMR" | "TND" => 3,
        "CLF" | "UYW" => 4,
        _ => 2,
    }
}

/// `Currency::normalize()`: the upper-cased three-letter code, or `None`.
pub fn normalize_currency(code: &str) -> Option<String> {
    let code = code.trim().to_uppercase();

    (code.len() == 3 && code.chars().all(|character| character.is_ascii_uppercase())).then_some(code)
}

/// `Currency::fromMinorUnits()`: `123456` cents → `"1234.56"`.
pub fn from_minor_units(amount: i64, currency: &str) -> String {
    let decimals = currency_decimals(currency);

    if decimals == 0 {
        return amount.to_string();
    }

    let sign = if amount < 0 { "-" } else { "" };
    let absolute = format!("{:0>width$}", amount.unsigned_abs(), width = decimals + 1);
    let split = absolute.len() - decimals;

    format!("{sign}{}.{}", &absolute[..split], &absolute[split..])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::locale::LocaleData;

    #[test]
    fn formats_like_icu_in_english() {
        let en = LocaleData::get("en");
        let numbers = [0.0, 1234.5, -1234.5, 0.005, 1_234_567.891];
        let formatted: Vec<String> = numbers.iter().map(|number| format_number(*number, None, None, en)).collect();
        assert_eq!(formatted, ["0", "1,234.5", "-1,234.5", "0.005", "1,234,567.891"]);
        let formatted: Vec<String> = numbers.iter().map(|number| format_number(*number, Some(2), None, en)).collect();
        assert_eq!(formatted, ["0.00", "1,234.50", "-1,234.50", "0.00", "1,234,567.89"]);
        let formatted: Vec<String> = numbers.iter().map(|number| format_number(*number, None, Some(1), en)).collect();
        assert_eq!(formatted, ["0", "1,234.5", "-1,234.5", "0", "1,234,567.9"]);
        let formatted: Vec<String> = numbers.iter().map(|number| format_currency(*number, "JPY", None, en)).collect();
        assert_eq!(formatted, ["¥0", "¥1,234", "-¥1,234", "¥0", "¥1,234,568"]);
        let formatted: Vec<String> = numbers.iter().map(|number| format_currency(*number, "BHD", None, en)).collect();
        assert_eq!(formatted, ["BHD\u{a0}0.000", "BHD\u{a0}1,234.500", "-BHD\u{a0}1,234.500", "BHD\u{a0}0.005", "BHD\u{a0}1,234,567.891"]);
        assert_eq!(format_currency(-0.001, "USD", None, en), "$0.00");
        assert_eq!(from_minor_units(-5, "USD"), "-0.05");
        assert_eq!(number_format(1_234_567.891, 0, ",", " "), "1 234 568");
    }
}
