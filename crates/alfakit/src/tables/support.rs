//! What columns, filters and the table share: the context a cell is rendered in, labels made
//! from names, URL checks, PHP-compatible JSON for fingerprints, and the query string parser.

use std::sync::Arc;

use serde_json::{Map, Value};

use crate::record::Record;
use crate::scope::Scope;

/// A row's place in the list, like Blade's `$loop`: `index`, `iteration`, `count`, …
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RowLoop {
    pub index: usize,
    pub count: usize,
}

impl RowLoop {
    pub fn iteration(&self) -> usize {
        self.index + 1
    }

    pub fn remaining(&self) -> usize {
        self.count.saturating_sub(self.index + 1)
    }

    pub fn first(&self) -> bool {
        self.index == 0
    }

    pub fn last(&self) -> bool {
        self.index + 1 == self.count
    }

    pub fn odd(&self) -> bool {
        self.iteration() % 2 == 1
    }

    pub fn even(&self) -> bool {
        self.iteration() % 2 == 0
    }
}

/// What a per-row callback of a column sees: the record, the cell's state (before
/// formatting), the request's scope and the row's place in the list.
pub struct Cell<'a> {
    pub record: &'a Record,
    pub state: &'a Value,
    pub scope: &'a Scope,
    pub row: RowLoop,
}

impl Cell<'_> {
    /// The state as text (`null` gives an empty string).
    pub fn text(&self) -> String {
        value_text(self.state)
    }
}

/// A callback per row: `Arc<dyn Fn(&Cell) -> T>`.
pub type RowFn<T> = Arc<dyn Fn(&Cell) -> T + Send + Sync>;

/// A value for every row, or one computed per row.
#[derive(Clone)]
pub enum PerRow<T> {
    Fixed(T),
    Each(RowFn<T>),
}

impl<T: Clone> PerRow<T> {
    pub fn get(&self, cell: &Cell) -> T {
        match self {
            Self::Fixed(value) => value.clone(),
            Self::Each(callback) => callback(cell),
        }
    }

    pub fn is_fixed(&self) -> bool {
        matches!(self, Self::Fixed(_))
    }
}

impl<T: Default> Default for PerRow<T> {
    fn default() -> Self {
        Self::Fixed(T::default())
    }
}

/// A value as display text (`null` → empty, strings unquoted, `true` → `1`, `false` → empty,
/// as PHP's string cast).
pub fn value_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Bool(true) => "1".into(),
        Value::Bool(false) => String::new(),
        Value::Number(number) => php_number(number),
        other => other.to_string(),
    }
}

/// A number as PHP prints it: `5`, `3.25`, `1.0E+25`-free decimals.
pub fn php_number(number: &serde_json::Number) -> String {
    if let Some(integer) = number.as_i64() {
        return integer.to_string();
    }

    let float = number.as_f64().unwrap_or_default();

    if float.fract() == 0.0 && float.abs() < 1e15 { format!("{float:.0}") } else { format!("{}", (float * 1e14).round() / 1e14) }
}

/// Whether a value is blank for a column: `null`, `""` or an empty list.
pub fn is_blank(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.is_empty(),
        Value::Array(items) => items.is_empty(),
        _ => false,
    }
}

/// PHP truthiness of a value.
pub fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => !(text.is_empty() || text == "0"),
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}

/// `filter_var($value, FILTER_VALIDATE_BOOLEAN)`: `1`, `true`, `on`, `yes` are true.
pub fn validate_bool(value: &Value) -> bool {
    match value {
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64() == Some(1.0),
        Value::String(text) => matches!(text.trim().to_ascii_lowercase().as_str(), "1" | "true" | "on" | "yes"),
        _ => false,
    }
}

const ACRONYMS: [&str; 30] = [
    "api", "cc", "css", "csv", "ean", "faq", "gps", "html", "iban", "id", "ip", "isbn", "json", "otp", "pdf", "pin", "seo", "sku", "sms", "ssn", "swift", "uri", "url", "utc", "uuid", "ulid", "upc",
    "vat", "vin", "xml",
];

/// A label from a name, as PHP's `Labels::fromName()`: `published_at` → `Published at`,
/// `author.name` → `Author`, `author_id` → `Author`, `meta.color` → `Meta color`.
pub fn label_from_name(name: &str) -> String {
    let mut segments: Vec<&str> = name.split('.').filter(|part| !part.is_empty()).collect();

    if segments.len() > 1 && segments.last().is_some_and(|last| matches!(last.to_ascii_lowercase().as_str(), "name" | "title" | "label")) {
        segments.pop();
    }

    let mut words: Vec<String> = Vec::new();

    for segment in segments {
        let mut segment = segment.to_owned();

        for suffix in ["_id", "Id", "_uuid", "_ulid"] {
            if let Some(stripped) = segment.strip_suffix(suffix) {
                segment = stripped.to_owned();
                break;
            }
        }

        if segment.is_empty() {
            segment = "id".into();
        }

        for word in snake(&segment).replace(['-', '_'], " ").split_whitespace() {
            let word = word.to_lowercase();
            words.push(if ACRONYMS.contains(&word.as_str()) { word.to_uppercase() } else { word });
        }
    }

    let joined = words.join(" ");
    let mut characters = joined.chars();

    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => String::new(),
    }
}

/// `camelCase` → `camel_case`.
fn snake(text: &str) -> String {
    let mut out = String::new();

    for (index, character) in text.chars().enumerate() {
        if character.is_uppercase() && index > 0 {
            out.push('_');
        }

        out.extend(character.to_lowercase());
    }

    out
}

/// English plural of the last word of a label (`post` → `posts`, `person` → `people`,
/// `category` → `categories`).
pub fn pluralize(label: &str) -> String {
    let (head, last) = match label.rsplit_once(' ') {
        Some((head, last)) => (format!("{head} "), last),
        None => (String::new(), label),
    };

    if last.is_empty() || (last.len() > 1 && last == last.to_uppercase()) || last.chars().any(|character| character.is_ascii_digit()) {
        return label.to_owned();
    }

    let lower = last.to_lowercase();
    let irregular = [("person", "people"), ("man", "men"), ("woman", "women"), ("child", "children"), ("mouse", "mice"), ("goose", "geese"), ("foot", "feet"), ("tooth", "teeth")];
    let uncountable = ["equipment", "information", "rice", "money", "species", "series", "fish", "sheep", "news", "data", "media"];

    let plural = if let Some((_, plural)) = irregular.iter().find(|(single, _)| *single == lower) {
        (*plural).to_owned()
    } else if uncountable.contains(&lower.as_str()) {
        lower.clone()
    } else if lower.ends_with('y') && !lower.ends_with("ay") && !lower.ends_with("ey") && !lower.ends_with("oy") && !lower.ends_with("uy") {
        format!("{}ies", &lower[..lower.len() - 1])
    } else if lower.ends_with('s') || lower.ends_with('x') || lower.ends_with('z') || lower.ends_with("ch") || lower.ends_with("sh") {
        format!("{lower}es")
    } else {
        format!("{lower}s")
    };

    let plural = if last.chars().next().is_some_and(char::is_uppercase) {
        let mut characters = plural.chars();
        characters.next().map(|first| first.to_uppercase().chain(characters).collect()).unwrap_or_default()
    } else {
        plural
    };

    format!("{head}{plural}")
}

/// The URL when it is safe to link: relative, `http(s)`, `mailto`, `tel`; never
/// `javascript:`, `data:` or `vbscript:`.
pub fn safe_url(url: &str) -> Option<String> {
    let trimmed = url.trim();

    if trimmed.is_empty() {
        return None;
    }

    let decoded = super::format::decode_entities(trimmed);
    let probe: String = decoded.chars().filter(|character| !character.is_whitespace() && !character.is_control()).collect::<String>().to_ascii_lowercase();

    match probe.split_once(':') {
        Some((scheme, _)) if !scheme.contains('/') && !scheme.contains('?') && !scheme.contains('#') => {
            matches!(scheme, "http" | "https" | "mailto" | "tel").then(|| trimmed.to_owned())
        }
        _ => Some(trimmed.to_owned()),
    }
}

/// A value as PHP's `json_encode()` writes it (`/` escaped, non-ASCII as `\uXXXX`), for
/// fingerprints that must match the PHP package's.
pub fn php_json(value: &Value) -> String {
    let mut out = String::new();
    write_php_json(value, &mut out);
    out
}

fn write_php_json(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        Value::Number(number) => out.push_str(&number.to_string()),
        Value::String(text) => {
            out.push('"');
            for character in text.chars() {
                match character {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '/' => out.push_str("\\/"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\t' => out.push_str("\\t"),
                    character if (character as u32) < 0x20 || (character as u32) > 0x7e => {
                        let mut buffer = [0u16; 2];
                        for unit in character.encode_utf16(&mut buffer) {
                            out.push_str(&format!("\\u{unit:04x}"));
                        }
                    }
                    character => out.push(character),
                }
            }
            out.push('"');
        }
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_php_json(item, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            // PHP encodes an array with keys 0..n as a list, and an empty array as `[]`.
            if map.is_empty() || is_list(map) {
                write_php_json(&Value::Array(map.values().cloned().collect()), out);
                return;
            }

            out.push('{');
            for (index, (key, item)) in map.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_php_json(&Value::String(key.clone()), out);
                out.push(':');
                write_php_json(item, out);
            }
            out.push('}');
        }
    }
}

/// Whether an object's keys are `0`, `1`, … in order (a PHP list).
pub fn is_list(map: &Map<String, Value>) -> bool {
    map.keys().enumerate().all(|(index, key)| *key == index.to_string())
}

/// Objects with keys `0..n` become arrays, recursively (how PHP's JSON shows a parsed query).
pub fn php_lists(value: Value) -> Value {
    match value {
        Value::Object(map) if !map.is_empty() && is_list(&map) => Value::Array(map.into_iter().map(|(_, item)| php_lists(item)).collect()),
        Value::Object(map) => Value::Object(map.into_iter().map(|(key, item)| (key, php_lists(item))).collect()),
        Value::Array(items) => Value::Array(items.into_iter().map(php_lists).collect()),
        other => other,
    }
}

/// The items of a list-like value: an array, an object (a parsed `key[]=…`), or one scalar.
pub fn list_items(value: &Value) -> Vec<Value> {
    match value {
        Value::Array(items) => items.clone(),
        Value::Object(map) => map.values().cloned().collect(),
        Value::Null => Vec::new(),
        other => vec![other.clone()],
    }
}

/// The hex MD5 of a text.
pub fn md5_hex(text: &str) -> String {
    use md5::Digest;

    let digest = md5::Md5::digest(text.as_bytes());

    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The hex SHA-1 of a text.
pub fn sha1_hex(text: &str) -> String {
    use sha1::Digest;

    let digest = sha1::Sha1::digest(text.as_bytes());

    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

// ---------------------------------------------------------------- query string

/// Parses a query string the way PHP's `parse_str()` does: `filters[status][value]=draft`
/// nests, `columns[]=a&columns[]=b` appends (keys `0`, `1`), `+` is a space.
pub fn parse_query(query: &str) -> Map<String, Value> {
    let mut root = Map::new();

    for pair in query.trim_start_matches('?').split('&').filter(|pair| !pair.is_empty()) {
        let (raw_key, raw_value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = url_decode(raw_key);
        let value = Value::String(url_decode(raw_value));
        let (base, mut rest) = match key.find('[') {
            Some(open) if open > 0 => (key[..open].to_owned(), &key[open..]),
            _ => (key.clone(), ""),
        };

        // PHP turns spaces and dots of the base name into underscores.
        let base = base.replace([' ', '.'], "_");
        let mut path: Vec<Option<String>> = Vec::new();

        while let Some(stripped) = rest.strip_prefix('[') {
            let Some(close) = stripped.find(']') else { break };
            let segment = &stripped[..close];
            path.push(if segment.is_empty() { None } else { Some(segment.to_owned()) });
            rest = &stripped[close + 1..];
        }

        insert(&mut root, Some(base), &path, value);
    }

    root
}

fn insert(target: &mut Map<String, Value>, key: Option<String>, path: &[Option<String>], value: Value) {
    let key = key.unwrap_or_else(|| next_index(target));

    if path.is_empty() {
        target.insert(key, value);
        return;
    }

    let entry = target.entry(key).or_insert_with(|| Value::Object(Map::new()));

    if !entry.is_object() {
        *entry = Value::Object(Map::new());
    }

    if let Value::Object(child) = entry {
        insert(child, path[0].clone(), &path[1..], value);
    }
}

fn next_index(map: &Map<String, Value>) -> String {
    map.keys().filter_map(|key| key.parse::<u64>().ok()).max().map_or(0, |max| max + 1).to_string()
}

/// Percent-decoding with `+` as a space.
pub fn url_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        match bytes[index] {
            b'+' => out.push(b' '),
            b'%' if index + 2 < bytes.len() => match std::str::from_utf8(&bytes[index + 1..index + 3]).ok().and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
                Some(byte) => {
                    out.push(byte);
                    index += 2;
                }
                None => out.push(b'%'),
            },
            byte => out.push(byte),
        }

        index += 1;
    }

    String::from_utf8_lossy(&out).into_owned()
}

/// Percent-encoding of a query-string component.
pub fn url_encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn labels() {
        assert_eq!(label_from_name("author.name"), "Author");
        assert_eq!(label_from_name("published_at"), "Published at");
        assert_eq!(label_from_name("meta.color"), "Meta color");
        assert_eq!(label_from_name("category_id"), "Category");
        assert_eq!(label_from_name("post.author.name"), "Post author");
        assert_eq!(label_from_name("csv"), "CSV");
        assert_eq!(label_from_name("author.email"), "Author email");
        assert_eq!(pluralize("person"), "people");
        assert_eq!(pluralize("post"), "posts");
    }

    #[test]
    fn query_strings() {
        let parsed = parse_query("filters[status][value]=draft&columns[]=a&columns[]=b&search=al%20ph&x=1+2&filters[0][value]=x");

        assert_eq!(Value::Object(parsed), json!({"filters": {"status": {"value": "draft"}, "0": {"value": "x"}}, "columns": {"0": "a", "1": "b"}, "search": "al ph", "x": "1 2"}));
        assert_eq!(url_decode("50%25_"), "50%_");
        assert_eq!(url_decode("100%"), "100%");
    }

    #[test]
    fn php_json_matches() {
        assert_eq!(php_json(&json!([[], null, {}, null])), "[[],null,[],null]");
        assert_eq!(php_json(&json!({"a": "x/y"})), "{\"a\":\"x\\/y\"}");
    }
}
