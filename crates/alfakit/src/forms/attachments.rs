//! Images inserted in a `RichEditor` or `MarkdownEditor` while editing: uploaded to
//! `_alfakit/uploads` and referenced by their temporary key (`<img src="tmp:…">`,
//! `![alt](tmp:…)`). The field's rules check them against its attachment types and size (PHP
//! `findFileAttachmentError()`); saving the form moves them to the attachments disk and
//! directory and points them at the stored file's URL (PHP `storeFileAttachments()`). Keys that
//! are malformed, expired, someone else's or not accepted are removed with their image, so the
//! saved content never references a temporary file.

use std::collections::HashMap;

use laravel::storage;
use laravel::validation::{Field as RuleField, InputValue, RuleError, ValidationRule};
use serde_json::Value;

use super::file_upload::{TEMPORARY_DIRECTORY, TEMPORARY_PREFIX, TemporaryUpload, find_temporary, owner_of, temporary_name, text};
use crate::scope::Scope;

/// Where and what an editor stores.
pub(crate) struct AttachmentOptions<'a> {
    pub disk: &'a str,
    pub directory: Option<&'a str>,
    pub accepted_file_types: &'a [String],
    /// Kilobytes.
    pub max_size: u64,
}

/// Why an upload can't be inserted as an image (a translation key), or `None`: only raster
/// images (SVG can carry script) of the accepted types, up to the maximum size.
fn attachment_error(upload: &TemporaryUpload, accepted: &[String], max_size: u64) -> Option<&'static str> {
    let mime = upload.mime.to_lowercase();

    if !mime.starts_with("image/") || mime.starts_with("image/svg") {
        return Some(text::INVALID_TYPE);
    }

    let accepted = accepted.iter().any(|kind| {
        let kind = kind.trim().to_lowercase();

        kind == mime || kind == "*/*" || kind.strip_suffix('*').is_some_and(|group| kind.ends_with("/*") && mime.starts_with(group))
    });

    if !accepted {
        return Some(text::INVALID_TYPE);
    }

    (upload.size.div_ceil(1024) > max_size).then_some("forms.file_upload.too_large")
}

/// The temporary keys a text mentions (`tmp:` followed by letters, digits and dots).
fn mentioned_keys(text: &str) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    let mut rest = text;

    while let Some(start) = rest.find(TEMPORARY_PREFIX) {
        let after = &rest[start + TEMPORARY_PREFIX.len()..];
        let length = after.find(|character: char| !(character.is_ascii_alphanumeric() || character == '.')).unwrap_or(after.len());
        let key = format!("{TEMPORARY_PREFIX}{}", &after[..length]);

        if length > 0 && !keys.contains(&key) {
            keys.push(key);
        }

        rest = &after[length..];
    }

    keys
}

/// The texts of an editor's value: the content, or each language's.
fn texts(value: &Value) -> Vec<&str> {
    match value {
        Value::String(text) => vec![text.as_str()],
        Value::Object(map) => map.values().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

/// The byte index of the next `<img` tag in `text`.
fn find_image_tag(text: &str) -> Option<usize> {
    let lower = text.to_ascii_lowercase();
    let mut from = 0;

    while let Some(found) = lower[from..].find("<img") {
        let start = from + found;
        let next = lower.as_bytes().get(start + 4);

        if next.is_none_or(|byte| byte.is_ascii_whitespace() || *byte == b'/' || *byte == b'>') {
            return Some(start);
        }

        from = start + 4;
    }

    None
}

/// The length of the tag at the start of `tag` (through its `>`, quotes respected).
fn tag_length(tag: &str) -> usize {
    let mut quote: Option<u8> = None;

    for (index, byte) in tag.bytes().enumerate() {
        match quote {
            Some(open) if byte == open => quote = None,
            Some(_) => {}
            None if byte == b'"' || byte == b'\'' => quote = Some(byte),
            None if byte == b'>' => return index + 1,
            None => {}
        }
    }

    tag.len()
}

/// The byte range of the tag's first `src` value, when it is a temporary key.
fn temporary_source(tag: &str) -> Option<(usize, usize)> {
    let bytes = tag.as_bytes();
    let mut position = 4;

    while position < bytes.len() {
        while position < bytes.len() && (bytes[position].is_ascii_whitespace() || bytes[position] == b'/') {
            position += 1;
        }

        if position >= bytes.len() || bytes[position] == b'>' {
            return None;
        }

        let name_start = position;
        while position < bytes.len() && !(bytes[position].is_ascii_whitespace() || matches!(bytes[position], b'=' | b'>' | b'/')) {
            position += 1;
        }
        let name = &tag[name_start..position];

        while position < bytes.len() && bytes[position].is_ascii_whitespace() {
            position += 1;
        }

        let mut value = None;

        if bytes.get(position) == Some(&b'=') {
            position += 1;
            while position < bytes.len() && bytes[position].is_ascii_whitespace() {
                position += 1;
            }

            match bytes.get(position) {
                Some(&quote @ (b'"' | b'\'')) => {
                    let start = position + 1;
                    let end = tag[start..].find(quote as char).map_or(tag.len(), |offset| start + offset);
                    value = Some((start, end));
                    position = end + 1;
                }
                _ => {
                    let start = position;
                    while position < bytes.len() && !(bytes[position].is_ascii_whitespace() || bytes[position] == b'>') {
                        position += 1;
                    }
                    value = Some((start, position));
                }
            }
        }

        if name.eq_ignore_ascii_case("src") {
            return value.filter(|(start, end)| crate::html::decode_entities(&tag[*start..*end]).trim_start().to_ascii_lowercase().starts_with(TEMPORARY_PREFIX));
        }
    }

    None
}

/// Rewrites the images whose source is a temporary key: `resolve` gives the stored URL, or
/// `None` to remove the image. HTML `<img src="tmp:…">` and Markdown `![alt](tmp:…)`.
fn rewrite(text: &str, resolve: &mut dyn FnMut(&str) -> Option<String>) -> String {
    let mut html = String::with_capacity(text.len());
    let mut rest = text;

    while let Some(start) = find_image_tag(rest) {
        html.push_str(&rest[..start]);
        let end = start + tag_length(&rest[start..]);
        let tag = &rest[start..end];

        match temporary_source(tag) {
            None => html.push_str(tag),
            Some((value_start, value_end)) => {
                let key = crate::html::decode_entities(&tag[value_start..value_end]).trim().to_owned();

                if let Some(url) = resolve(&key) {
                    html.push_str(&tag[..value_start]);
                    html.push_str(&crate::html::escape(&url));
                    html.push_str(&tag[value_end..]);
                }
            }
        }

        rest = &rest[end..];
    }

    html.push_str(rest);

    // Markdown: `![alt](tmp:…)`, the alt without `]`, the key up to `)` without spaces.
    let mut markdown = String::with_capacity(html.len());
    let mut rest = html.as_str();

    while let Some(start) = rest.find("![") {
        let after = &rest[start + 2..];
        let image = after.find(']').and_then(|alt_end| {
            let source = after[alt_end + 1..].strip_prefix('(')?;
            let key_length = source.find(|character: char| character == ')' || character.is_whitespace())?;

            (source[..key_length].starts_with(TEMPORARY_PREFIX) && source[key_length..].starts_with(')')).then(|| (&after[..alt_end], &source[..key_length], alt_end + 2 + key_length + 1))
        });

        match image {
            Some((alt, key, length)) => {
                markdown.push_str(&rest[..start]);
                if let Some(url) = resolve(key) {
                    markdown.push_str(&format!("![{alt}]({url})"));
                }
                rest = &after[length..];
            }
            None => {
                markdown.push_str(&rest[..start + 2]);
                rest = after;
            }
        }
    }

    markdown.push_str(rest);
    markdown
}

/// Stores the images an editor's value references by temporary key and returns the value
/// with their URLs; images that can't be stored are removed.
pub(crate) async fn store(value: Value, options: &AttachmentOptions<'_>, scope: &Scope) -> laravel::Result<Value> {
    if !texts(&value).iter().any(|text| text.contains(TEMPORARY_PREFIX)) {
        return Ok(value);
    }

    // The keys the images use, then each stored once (a key repeated or in several languages).
    let mut keys: Vec<String> = Vec::new();
    for text in texts(&value) {
        rewrite(text, &mut |key| {
            if !keys.iter().any(|known| known == key) {
                keys.push(key.to_owned());
            }
            Some(String::new())
        });
    }

    let owner = owner_of(&scope.user.key);
    let mut stored: HashMap<String, Option<String>> = HashMap::new();

    for key in keys {
        let url = store_one(&key, options, &owner).await?;
        stored.insert(key, url);
    }

    let mut resolve = |key: &str| stored.get(key).cloned().flatten();

    Ok(match value {
        Value::String(text) => Value::String(rewrite(&text, &mut resolve)),
        Value::Object(map) => Value::Object(map.into_iter().map(|(code, item)| (code, if let Value::String(text) = item { Value::String(rewrite(&text, &mut resolve)) } else { item })).collect()),
        other => other,
    })
}

/// The URL of an upload moved to the attachments disk, or `None` when it can't be stored.
async fn store_one(key: &str, options: &AttachmentOptions<'_>, owner: &str) -> laravel::Result<Option<String>> {
    let Some(name) = temporary_name(key) else { return Ok(None) };
    let Some(upload) = find_temporary(key).await.filter(|upload| upload.owner == owner) else { return Ok(None) };

    if attachment_error(&upload, options.accepted_file_types, options.max_size).is_some() {
        return Ok(None);
    }

    let disk = storage::disk(options.disk)?;
    let destination = match options.directory.map(|directory| directory.trim_matches('/')) {
        Some(directory) if !directory.is_empty() => format!("{directory}/{name}"),
        _ => name.to_owned(),
    };
    // The URL first: a disk without public URLs fails before anything moves.
    let url = disk.url(&destination).await?;
    let temporary = storage::default_disk()?;
    let source = format!("{TEMPORARY_DIRECTORY}/{name}");
    let Ok(bytes) = temporary.get(&source).await else { return Ok(None) };

    disk.put(&destination, bytes.to_vec()).await?;
    let _ = temporary.delete(&source).await;
    let _ = temporary.delete(&format!("{source}.json")).await;

    Ok(Some(url))
}

/// Fails when an image inserted while editing can't be stored (wrong type or too large).
/// Unknown, expired and other users' keys are not errors: saving drops them.
pub(crate) struct AttachmentRule {
    pub accepted_file_types: Vec<String>,
    pub max_size: u64,
    pub owner: String,
    /// The messages in the request's language, by translation key.
    pub messages: HashMap<&'static str, String>,
}

impl AttachmentRule {
    pub(crate) fn new(accepted_file_types: &[String], max_size: u64, scope: &Scope) -> Self {
        let messages = [text::INVALID_TYPE, "forms.file_upload.too_large"].into_iter().map(|key| (key, scope.t(key))).collect();

        Self { accepted_file_types: accepted_file_types.to_vec(), max_size, owner: owner_of(&scope.user.key), messages }
    }
}

impl ValidationRule for AttachmentRule {
    async fn validate(&self, field: &RuleField<'_>) -> Result<(), RuleError> {
        let Some(InputValue::String(content)) = field.value else { return Ok(()) };

        for key in mentioned_keys(content) {
            let Some(upload) = find_temporary(&key).await.filter(|upload| upload.owner == self.owner) else { continue };

            if let Some(error) = attachment_error(&upload, &self.accepted_file_types, self.max_size) {
                return Err(field.reject(self.messages.get(error).map_or(error, String::as_str)));
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn upload(mime: &str, size: u64) -> TemporaryUpload {
        TemporaryUpload { name: "a".into(), size, mime: mime.into(), owner: "user:1".into() }
    }

    #[test]
    fn rewrites_html_and_markdown_images() {
        let mut resolve = |key: &str| (key == "tmp:A.png").then(|| "/storage/a & b.png".to_owned());
        let html = r#"<p>x</p><img alt="cover.png" src="tmp:A.png"><IMG src='tmp:B.png' alt=b /><img src="/kept.png"><imgx src="tmp:A.png">"#;

        assert_eq!(rewrite(html, &mut resolve), r#"<p>x</p><img alt="cover.png" src="/storage/a &amp; b.png"><img src="/kept.png"><imgx src="tmp:A.png">"#);
        assert_eq!(rewrite("a ![cover](tmp:A.png) b ![x](tmp:B.png) ![y](/z.png) ![", &mut resolve), "a ![cover](/storage/a & b.png) b  ![y](/z.png) ![");
    }

    #[test]
    fn the_stored_urls_survive_sanitising_and_markdown() {
        for url in ["http://localhost/storage/editor/A.png", "/storage/editor/A.png"] {
            let html = format!(r#"<img alt="cover.png" src="{url}">"#);

            assert!(crate::forms::editors::sanitize_html(&html, None).contains(&format!(r#"src="{url}""#)), "{url}");
            assert!(crate::html::markdown(&format!("![cover]({url})")).contains(&format!(r#"src="{url}""#)), "{url}");
        }

        // A key left behind is dropped by the sanitiser.
        assert!(!crate::forms::editors::sanitize_html(r#"<img src="tmp:A.png">"#, None).contains("tmp:"));
    }

    #[test]
    fn finds_the_keys_a_text_mentions() {
        assert_eq!(mentioned_keys("<img src=\"tmp:A.png\"> tmp:A.png tmp: tmp:B"), ["tmp:A.png", "tmp:B"]);
    }

    #[test]
    fn only_accepted_raster_images_within_the_size() {
        let accepted = vec!["image/png".to_owned(), "image/*".to_owned()];

        assert_eq!(attachment_error(&upload("image/png", 1024), &accepted, 1), None);
        assert_eq!(attachment_error(&upload("image/png", 1025), &accepted, 1), Some("forms.file_upload.too_large"));
        assert_eq!(attachment_error(&upload("image/svg+xml", 10), &accepted, 1), Some(text::INVALID_TYPE));
        assert_eq!(attachment_error(&upload("application/pdf", 10), &["*/*".to_owned()], 1), Some(text::INVALID_TYPE));
        assert_eq!(attachment_error(&upload("image/gif", 10), &["image/png".to_owned()], 1), Some(text::INVALID_TYPE));
    }
}
