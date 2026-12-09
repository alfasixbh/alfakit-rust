//! Small text helpers.

/// `posts` → `Posts`.
pub fn headline(text: &str) -> String {
    let mut characters = text.chars();

    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => String::new(),
    }
}

const ACRONYMS: &[&str] = &[
    "api", "cc", "css", "csv", "ean", "faq", "gps", "html", "iban", "id", "ip", "isbn", "json", "otp", "pdf", "pin", "seo", "sku", "sms", "ssn", "swift", "uri", "url", "utc", "uuid", "ulid", "upc",
    "vat", "vin", "xml",
];

/// A label made from a name, like the PHP package's `Labels::fromName()`: `first_name` →
/// `First name`, `category_id` → `Category`, `website_url` → `Website URL`. For a relationship
/// path (infolist entries, table columns) every segment counts and a trailing `name`/`title`/
/// `label` is dropped (`customer.name` → `Customer`); otherwise only the last segment does
/// (form fields: `meta.seo_title` → `SEO title`).
pub fn label_from_name(name: &str, is_relationship_path: bool) -> String {
    let mut segments: Vec<&str> = name.split('.').filter(|part| !part.is_empty()).collect();

    if !is_relationship_path {
        segments = segments.last().copied().into_iter().collect();
    }

    if segments.len() > 1 && segments.last().is_some_and(|last| ["name", "title", "label"].contains(&last.to_lowercase().as_str())) {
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

        let spaced = snake(&segment).replace(['-', '_'], " ");

        for word in spaced.split_whitespace() {
            let word = word.to_lowercase();
            words.push(if ACRONYMS.contains(&word.as_str()) { word.to_uppercase() } else { word });
        }
    }

    headline(&words.join(" "))
}

/// Laravel's `Str::snake()`: `createdAt` → `created_at`.
fn snake(text: &str) -> String {
    if text.chars().all(|character| !character.is_uppercase()) {
        return text.to_owned();
    }

    let compact: String = text.split_whitespace().map(|word| headline(word)).collect();
    let characters: Vec<char> = compact.chars().collect();
    let mut snake = String::new();

    for (index, character) in characters.iter().enumerate() {
        snake.push(*character);

        if characters.get(index + 1).is_some_and(|next| next.is_uppercase()) {
            snake.push('_');
        }
    }

    snake.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::label_from_name;

    #[test]
    fn labels_from_names() {
        let cases = [
            ("name", "Name"),
            ("first_name", "First name"),
            ("firstName", "First name"),
            ("author.name", "Author"),
            ("author.title", "Author"),
            ("category_id", "Category"),
            ("author_uuid", "Author"),
            ("userId", "User"),
            ("api_key", "API key"),
            ("html_url", "HTML URL"),
            ("meta.seo_title", "Meta SEO title"),
            ("iban", "IBAN"),
            ("customer.profile.bio", "Customer profile bio"),
            ("createdAt", "Created at"),
        ];

        for (name, label) in cases {
            assert_eq!(label_from_name(name, true), label, "{name}");
        }

        assert_eq!(label_from_name("meta.seo_title", false), "SEO title");
    }
}

/// Laravel's `Str::slug()` for the common cases: `Search engine` → `search-engine`.
pub fn slug(text: &str) -> String {
    let folded: String = text
        .chars()
        .map(|character| match character {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ý' | 'ÿ' => 'y',
            other => other,
        })
        .collect::<String>()
        .replace('@', "-at-")
        .to_lowercase();

    folded.split(|character: char| !character.is_alphanumeric()).filter(|part| !part.is_empty()).collect::<Vec<_>>().join("-")
}
