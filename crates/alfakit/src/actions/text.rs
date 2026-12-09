//! Text helpers the actions and notifications share with the PHP package: labels made from
//! names (`Labels::fromName`, `Str::headline`), safe URLs (`Url::sanitize`), icon aliases
//! (`Icons::resolve`) and HTML escaping (`e()`).

/// Words kept in capitals in labels made from names (`Labels::ACRONYMS`).
const ACRONYMS: &[&str] = &[
    "api", "cc", "css", "csv", "ean", "faq", "gps", "html", "iban", "id", "ip", "isbn", "json", "otp", "pdf", "pin", "seo", "sku", "sms",
    "ssn", "swift", "uri", "url", "utc", "uuid", "ulid", "upc", "vat", "vin", "xml",
];

/// The words of a name: `forceDelete` → `force delete`, `view_post` → `view post`.
fn words(name: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut previous_lower = false;

    for character in name.chars() {
        if character == '_' || character == '-' || character.is_whitespace() {
            if !current.is_empty() {
                words.push(std::mem::take(&mut current));
            }
            previous_lower = false;
            continue;
        }

        if character.is_uppercase() && previous_lower && !current.is_empty() {
            words.push(std::mem::take(&mut current));
        }

        previous_lower = character.is_lowercase() || character.is_ascii_digit();
        current.push(character);
    }

    if !current.is_empty() {
        words.push(current);
    }

    words
}

fn upper_first(text: &str) -> String {
    let mut characters = text.chars();

    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => String::new(),
    }
}

/// A label from a name, as PHP's `Labels::fromName`: `forceDelete` → `Force delete`,
/// `author_id` → `Author`, `api_key` → `API key`.
pub fn label_from_name(name: &str) -> String {
    let mut segments: Vec<&str> = name.split('.').filter(|part| !part.is_empty()).collect();

    if segments.len() > 1 && segments.last().is_some_and(|last| ["name", "title", "label"].contains(&last.to_lowercase().as_str())) {
        segments.pop();
    }

    let mut all = Vec::new();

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

        for word in words(&segment) {
            let word = word.to_lowercase();
            all.push(if ACRONYMS.contains(&word.as_str()) { word.to_uppercase() } else { word });
        }
    }

    upper_first(&all.join(" "))
}

/// Every word capitalised, as Laravel's `Str::headline`: `view_post` → `View Post`.
pub fn headline(name: &str) -> String {
    words(name).iter().map(|word| upper_first(word)).collect::<Vec<_>>().join(" ")
}

/// `None` for URLs that could run script (`javascript:`, `data:`…), as PHP's `Url::sanitize`.
pub fn sanitize_url(url: &str) -> Option<String> {
    let url = url.trim();

    if url.is_empty() {
        return None;
    }

    let probe: String = decode_entities(url).chars().filter(|character| !character.is_control() && !character.is_whitespace() && *character != '\u{FEFF}').collect();

    if probe.starts_with("//") || probe.starts_with("\\\\") || probe.starts_with("/\\") || probe.starts_with("\\/") {
        return Some(url.to_owned());
    }

    let before_path = probe.split(['/', '?', '#']).next().unwrap_or_default();

    let Some((scheme, _)) = before_path.split_once(':') else {
        return Some(url.to_owned());
    };

    let scheme = scheme.to_lowercase();
    let valid = scheme.chars().next().is_some_and(|first| first.is_ascii_lowercase())
        && scheme.chars().all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || "+.-".contains(character));

    (valid && ["http", "https", "mailto", "tel"].contains(&scheme.as_str())).then(|| url.to_owned())
}

fn decode_entities(text: &str) -> String {
    let mut decoded = text.to_owned();

    for _ in 0..3 {
        let next = decode_once(&decoded);

        if next == decoded {
            break;
        }

        decoded = next;
    }

    decoded
}

/// Decodes numeric entities (`&#58;`, `&#x3a;`, with or without `;`) and the named ones that
/// can hide a scheme.
fn decode_once(text: &str) -> String {
    let named = text.replace("&colon;", ":").replace("&Tab;", "").replace("&NewLine;", "").replace("&amp;", "&");
    let mut output = String::with_capacity(named.len());
    let mut rest = named.as_str();

    while let Some(start) = rest.find("&#") {
        output.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let (hex, digits_start) = if after.starts_with(['x', 'X']) { (true, 1) } else { (false, 0) };
        let digits: String = after[digits_start..].chars().take_while(|character| if hex { character.is_ascii_hexdigit() } else { character.is_ascii_digit() }).collect();
        let code = if hex { u32::from_str_radix(&digits, 16).ok() } else { digits.parse::<u32>().ok() };

        match code.and_then(char::from_u32).filter(|_| !digits.is_empty()) {
            Some(character) => {
                output.push(character);
                let consumed = digits_start + digits.len();
                rest = after[consumed..].strip_prefix(';').unwrap_or(&after[consumed..]);
            }
            None => {
                output.push_str("&#");
                rest = after;
            }
        }
    }

    output.push_str(rest);
    output
}

/// `e()`: text made safe to show as HTML.
pub fn escape_html(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());

    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#039;"),
            other => escaped.push(other),
        }
    }

    escaped
}

/// AlfaKit's icon aliases and their Lucide icons (`Icons::DEFAULTS`, the ones actions and
/// notifications use).
const ALIASES: &[(&str, &str)] = &[
    ("alfakit::actions.associate", "link"),
    ("alfakit::actions.attach", "link"),
    ("alfakit::actions.create", "plus"),
    ("alfakit::actions.delete", "trash-2"),
    ("alfakit::actions.detach", "unlink"),
    ("alfakit::actions.dissociate", "unlink"),
    ("alfakit::actions.edit", "pencil"),
    ("alfakit::actions.export", "download"),
    ("alfakit::actions.force-delete", "trash-2"),
    ("alfakit::actions.group", "ellipsis-vertical"),
    ("alfakit::actions.import", "upload"),
    ("alfakit::actions.modal.confirmation", "triangle-alert"),
    ("alfakit::actions.replicate", "copy"),
    ("alfakit::actions.restore", "rotate-ccw"),
    ("alfakit::actions.view", "eye"),
    ("alfakit::notifications.close-button", "x"),
    ("alfakit::notifications.danger", "circle-x"),
    ("alfakit::notifications.info", "info"),
    ("alfakit::notifications.success", "circle-check"),
    ("alfakit::notifications.warning", "triangle-alert"),
];

/// Heroicons whose Lucide name differs (`HeroiconMap`, the common ones).
const HEROICONS: &[(&str, &str)] = &[
    ("trash", "trash-2"),
    ("pencil-square", "square-pen"),
    ("magnifying-glass", "search"),
    ("x-mark", "x"),
    ("check-circle", "circle-check"),
    ("x-circle", "circle-x"),
    ("exclamation-triangle", "triangle-alert"),
    ("information-circle", "info"),
    ("arrow-path", "refresh-cw"),
    ("cog-6-tooth", "settings"),
    ("document-text", "file-text"),
    ("document-duplicate", "copy"),
    ("ellipsis-vertical", "ellipsis-vertical"),
    ("arrow-down-tray", "download"),
    ("arrow-up-tray", "upload"),
    ("user-circle", "circle-user"),
];

/// An icon name as the renderers read it: aliases resolved, `lucide-` and `heroicon-o-`
/// prefixes mapped to Lucide names.
pub fn resolve_icon(icon: &str) -> String {
    let icon = icon.trim();

    if let Some((_, lucide)) = ALIASES.iter().find(|(alias, _)| *alias == icon) {
        return (*lucide).to_owned();
    }

    if let Some(name) = icon.strip_prefix("lucide-").filter(|name| !name.is_empty()) {
        return name.to_owned();
    }

    for prefix in ["heroicon-o-", "heroicon-s-", "heroicon-m-", "heroicon-c-"] {
        if let Some(name) = icon.strip_prefix(prefix) {
            return HEROICONS.iter().find(|(hero, _)| *hero == name).map_or_else(|| name.to_owned(), |(_, lucide)| (*lucide).to_owned());
        }
    }

    icon.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels() {
        assert_eq!(label_from_name("forceDelete"), "Force delete");
        assert_eq!(label_from_name("go"), "Go");
        assert_eq!(label_from_name("author_id"), "Author");
        assert_eq!(headline("view_post"), "View Post");
        assert_eq!(headline("ext"), "Ext");
    }

    #[test]
    fn urls() {
        assert_eq!(sanitize_url("javascript:alert(1)"), None);
        assert_eq!(sanitize_url("/fx/posts").as_deref(), Some("/fx/posts"));
        assert_eq!(sanitize_url("https://example.com").as_deref(), Some("https://example.com"));
        assert_eq!(sanitize_url(" java\tscript:x"), None);
        assert_eq!(sanitize_url("java&#115;cript:alert(1)"), None);
        assert_eq!(sanitize_url("javascript&#x3A;alert(1)"), None);
        assert_eq!(sanitize_url("javascript&#0000058alert(1)"), None);
    }
}
