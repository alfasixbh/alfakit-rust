//! HTML in schemas: trusted markup ([`HtmlString`]), escaped text ([`Content`]), the HTML
//! sanitiser and URL checks. Mirrors the PHP package's `Support\Html` and `Support\Url`:
//! plain strings are escaped (`Html::from()`), strings meant as HTML are sanitised with the
//! same allowlist (`Html::defaultSanitizerConfig()`, Symfony's HTML sanitiser), and
//! [`HtmlString`]s are trusted unless asked otherwise.
//!
//! The sanitiser is a small allowlist tokenizer, not a spec-compliant HTML5 parser: anything
//! it does not recognise as an allowed element, attribute or URL is dropped.

use std::fmt;

/// Markup the application trusts (`Illuminate\Support\HtmlString`): sent as is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HtmlString(pub String);

impl HtmlString {
    /// An empty one.
    pub fn new(html: impl Into<String>) -> Self {
        Self(html.into())
    }

    /// PHP's `asStr()`.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for HtmlString {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Text or trusted markup, for options that accept both (`string|Htmlable` in PHP).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Content {
    /// Text: escaped where PHP uses `Html::from()`.
    Text(String),
    /// Trusted markup.
    Html(HtmlString),
}

impl Content {
    /// The value as the PHP package sends it where it uses `Html::from()`: text is escaped,
    /// markup kept.
    pub fn escaped(&self) -> String {
        match self {
            Self::Text(text) => escape(text),
            Self::Html(html) => html.0.clone(),
        }
    }

    /// The value as is (text unescaped, markup as markup): where PHP sends `toHtml()` or the
    /// string itself (section headings).
    pub fn raw(&self) -> String {
        match self {
            Self::Text(text) => text.clone(),
            Self::Html(html) => html.0.clone(),
        }
    }

    /// PHP's `isHtml()`.
    pub fn is_html(&self) -> bool {
        matches!(self, Self::Html(_))
    }
}

impl From<&str> for Content {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl From<String> for Content {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<&String> for Content {
    fn from(text: &String) -> Self {
        Self::Text(text.clone())
    }
}

impl From<HtmlString> for Content {
    fn from(html: HtmlString) -> Self {
        Self::Html(html)
    }
}

/// `trim(strip_tags($html))`: the text of HTML without its tags and comments (entities stay as
/// they are), for listing rich text as plain text.
pub fn strip_tags(html: &str) -> String {
    let mut text = String::with_capacity(html.len());
    let mut rest = html;

    while let Some(start) = rest.find('<') {
        text.push_str(&rest[..start]);
        let tag = &rest[start..];
        let end = if tag.starts_with("<!--") { tag.find("-->").map(|end| end + 3) } else { tag.find('>').map(|end| end + 1) };

        match end {
            Some(end) => rest = &tag[end..],
            None => {
                rest = "";
                break;
            }
        }
    }

    text.push_str(rest);
    text.trim().to_owned()
}

/// `e()`: `htmlspecialchars($text, ENT_QUOTES)`.
pub fn escape(text: &str) -> String {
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

/// Symfony's `StringSanitizer::encodeHtmlEntities()`: how the sanitiser writes text and
/// attribute values back.
fn encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());

    for character in text.chars() {
        match character {
            '&' => encoded.push_str("&amp;"),
            '<' => encoded.push_str("&lt;"),
            '>' => encoded.push_str("&gt;"),
            '"' => encoded.push_str("&#34;"),
            '\'' => encoded.push_str("&#039;"),
            '+' => encoded.push_str("&#43;"),
            '=' => encoded.push_str("&#61;"),
            '@' => encoded.push_str("&#64;"),
            '`' => encoded.push_str("&#96;"),
            '＜' => encoded.push_str("&#xFF1C;"),
            '＞' => encoded.push_str("&#xFF1E;"),
            '＋' => encoded.push_str("&#xFF0B;"),
            '＝' => encoded.push_str("&#xFF1D;"),
            '＠' => encoded.push_str("&#xFF20;"),
            '｀' => encoded.push_str("&#xFF40;"),
            other => encoded.push(other),
        }
    }

    encoded
}

/// Named entities the decoder knows (the ones markup and attacks use); others stay as written.
const ENTITIES: &[(&str, &str)] = &[
    ("amp", "&"),
    ("lt", "<"),
    ("gt", ">"),
    ("quot", "\""),
    ("apos", "'"),
    ("nbsp", "\u{a0}"),
    ("colon", ":"),
    ("Tab", "\t"),
    ("NewLine", "\n"),
    ("sol", "/"),
    ("bsol", "\\"),
    ("lpar", "("),
    ("rpar", ")"),
    ("period", "."),
    ("comma", ","),
    ("semi", ";"),
    ("equals", "="),
    ("num", "#"),
    ("excl", "!"),
    ("quest", "?"),
    ("percnt", "%"),
    ("plus", "+"),
    ("commat", "@"),
    ("copy", "©"),
    ("reg", "®"),
    ("hellip", "…"),
    ("mdash", "—"),
    ("ndash", "–"),
    ("lsquo", "‘"),
    ("rsquo", "’"),
    ("ldquo", "“"),
    ("rdquo", "”"),
    ("zwj", "\u{200d}"),
    ("zwnj", "\u{200c}"),
];

/// Decodes character references (`&amp;`, `&#x09;`, `&colon;`) like
/// `html_entity_decode(…, ENT_QUOTES | ENT_HTML5)`.
pub fn decode_entities(text: &str) -> String {
    let mut decoded = String::with_capacity(text.len());
    let mut rest = text;

    while let Some(start) = rest.find('&') {
        decoded.push_str(&rest[..start]);
        rest = &rest[start..];

        let end = rest[1..].find(';').map(|index| index + 1).filter(|end| *end <= 33);
        let replacement = end.and_then(|end| {
            let name = &rest[1..end];

            if let Some(number) = name.strip_prefix('#') {
                let code = match number.strip_prefix(['x', 'X']) {
                    Some(hex) => u32::from_str_radix(hex, 16).ok(),
                    None => number.parse::<u32>().ok(),
                };

                code.and_then(char::from_u32).map(String::from)
            } else {
                ENTITIES.iter().find(|(entity, _)| *entity == name).map(|(_, value)| (*value).to_owned())
            }
        });

        match (end, replacement) {
            (Some(end), Some(replacement)) => {
                decoded.push_str(&replacement);
                rest = &rest[end + 1..];
            }
            _ => {
                decoded.push('&');
                rest = &rest[1..];
            }
        }
    }

    decoded.push_str(rest);
    decoded
}

// ---------------------------------------------------------------- URLs

/// `Html::markdown()`: CommonMark (tables, strikethrough) with raw HTML escaped, sanitised
/// with [`sanitize`].
pub fn markdown(markdown: &str) -> String {
    use pulldown_cmark::{Event, Options, Parser};

    let parser = Parser::new_ext(markdown, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH).map(|event| match event {
        Event::Html(html) | Event::InlineHtml(html) => Event::Text(html),
        other => other,
    });
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, parser);

    sanitize(&html)
}

/// The schemes `Url::sanitize()` allows by default.
pub const ALLOWED_URL_SCHEMES: &[&str] = &["http", "https", "mailto", "tel"];

/// `Url::sanitize()`: the trimmed URL when it is safe to put in an `href`, else `None`
/// (`javascript:`, `data:`, entity- or whitespace-obfuscated schemes, blank).
pub fn sanitize_url(url: &str) -> Option<String> {
    sanitize_url_with(url, ALLOWED_URL_SCHEMES)
}

/// [`sanitize_url`] with other allowed schemes.
pub fn sanitize_url_with(url: &str, schemes: &[&str]) -> Option<String> {
    let url = url.trim();

    if url.is_empty() {
        return None;
    }

    is_safe_url(url, schemes).then(|| url.to_owned())
}

/// `Url::safeRedirect()`: the URL when the browser may be sent there after an action, else
/// `None` (as if no URL had been set). `host` is the current request's host.
///
/// Allowed: a path on this site (`/`, then anything but a second `/`: `/admin/posts?page=2#x`),
/// and an absolute `http(s)` URL without user info whose host is the request's (compared
/// without case, port or scheme). With `external`, an absolute `http(s)` URL on any host
/// (a payment page). Never allowed: control characters or a backslash anywhere,
/// protocol-relative (`//host`) or slash-less relative URLs (`posts/1`, `?page=2`), other
/// schemes (`javascript:`, `mailto:`), user info.
pub fn safe_redirect(url: &str, external: bool, host: Option<&str>) -> Option<String> {
    // PHP's `trim()`: space, tab, newline, carriage return, NUL and vertical tab.
    let url = url.trim_matches([' ', '\t', '\n', '\r', '\0', '\u{0b}']);

    if url.is_empty() || url.chars().any(|character| character.is_ascii_control() || character == '\\') {
        return None;
    }

    if let Some(path) = url.strip_prefix('/') {
        return (!path.starts_with('/')).then(|| url.to_owned());
    }

    let parts = UrlParts::parse(url)?;

    if parts.scheme != "http" && parts.scheme != "https" {
        return None;
    }

    let same_host = host.is_some_and(|host| parts.host.eq_ignore_ascii_case(UrlParts::host_of(host)));

    (external || same_host).then(|| url.to_owned())
}

/// `Url::isExternalRedirect()`: whether an allowed redirect leaves the request's origin
/// (`http://host:port`): an absolute URL with another scheme, host or port (the scheme's
/// default port when none is given). Paths never leave it.
pub fn is_external_redirect(url: &str, origin: &str) -> bool {
    let Some(target) = UrlParts::parse(url) else { return false };
    let Some(here) = UrlParts::parse(origin) else { return true };

    target.scheme != here.scheme || !target.host.eq_ignore_ascii_case(&here.host) || target.port() != here.port()
}

/// The parts of an absolute URL with an authority (`scheme://host[:port]/…`), as PHP's
/// `parse_url()` reads them; `None` for anything else or for user info.
struct UrlParts {
    scheme: String,
    host: String,
    port: Option<String>,
}

impl UrlParts {
    fn parse(url: &str) -> Option<Self> {
        let (scheme, rest) = url.split_once(':')?;
        let mut characters = scheme.chars();

        if !characters.next().is_some_and(|first| first.is_ascii_alphabetic()) || !characters.all(|character| character.is_ascii_alphanumeric() || "+-.".contains(character)) {
            return None;
        }

        let authority = rest.strip_prefix("//")?.split(['/', '?', '#']).next().unwrap_or_default();

        if authority.is_empty() || authority.contains('@') {
            return None;
        }

        let (host, port) = match authority.rsplit_once(':') {
            Some((host, port)) if !authority.ends_with(']') => {
                if !port.chars().all(|character| character.is_ascii_digit()) {
                    return None;
                }

                (host, (!port.is_empty()).then(|| port.to_owned()))
            }
            _ => (authority, None),
        };

        if host.is_empty() {
            return None;
        }

        Some(Self { scheme: scheme.to_ascii_lowercase(), host: host.to_owned(), port })
    }

    /// The host of a `Host` header value (`app.test:8080` → `app.test`, `[::1]:80` → `[::1]`).
    fn host_of(host: &str) -> &str {
        match host.rsplit_once(':') {
            Some((name, port)) if !host.ends_with(']') && port.chars().all(|character| character.is_ascii_digit()) => name,
            _ => host,
        }
    }

    fn port(&self) -> &str {
        match &self.port {
            Some(port) => port,
            None if self.scheme == "https" => "443",
            None => "80",
        }
    }
}

/// Adds `more` to HTML attributes as PHP's `Attributes::merge()` does (the
/// `extra…Attributes()` calls that add to earlier ones): `class` lists are joined without
/// repeats (an array or a `{class: bool}` object is read like Blade's `@class`), `style` is
/// joined with `; `, any other attribute is replaced.
pub fn merge_attributes(attributes: &mut serde_json::Map<String, serde_json::Value>, more: serde_json::Map<String, serde_json::Value>) {
    use serde_json::Value;

    fn classes(value: &Value) -> Vec<String> {
        match value {
            Value::String(text) => text.split_whitespace().map(str::to_owned).collect(),
            Value::Array(items) => items.iter().flat_map(classes).collect(),
            Value::Object(map) => map.iter().filter(|(_, on)| on.as_bool().unwrap_or(!on.is_null())).flat_map(|(name, _)| classes(&Value::String(name.clone()))).collect(),
            Value::Number(number) => vec![number.to_string()],
            _ => Vec::new(),
        }
    }

    for (name, value) in more {
        let merged = match (name.as_str(), attributes.get(&name)) {
            ("class", Some(earlier)) if !earlier.is_null() => {
                let mut joined: Vec<String> = Vec::new();

                for class in classes(earlier).into_iter().chain(classes(&value)) {
                    if !joined.contains(&class) {
                        joined.push(class);
                    }
                }

                Value::String(joined.join(" "))
            }
            ("class", _) if value.is_array() || value.is_object() => Value::String(classes(&value).join(" ")),
            ("style", Some(Value::String(earlier))) if value.is_string() => {
                let earlier = earlier.trim().trim_end_matches(';');
                let later = value.as_str().unwrap_or_default().trim();

                Value::String(match (earlier.is_empty(), later.is_empty()) {
                    (true, _) => later.to_owned(),
                    (false, true) => earlier.to_owned(),
                    (false, false) => format!("{earlier}; {later}"),
                })
            }
            _ => value,
        };

        attributes.insert(name, merged);
    }
}

fn is_ignored_in_scheme(character: char) -> bool {
    matches!(character, '\u{0}'..='\u{20}' | '\u{7f}' | '\u{80}'..='\u{a0}' | '\u{2000}'..='\u{200f}' | '\u{2028}'..='\u{202f}' | '\u{205f}'..='\u{206f}' | '\u{feff}')
}

fn is_safe_url(url: &str, schemes: &[&str]) -> bool {
    let mut probe = url.to_owned();

    for _ in 0..3 {
        let decoded = decode_entities(&probe);

        if decoded == probe {
            break;
        }

        probe = decoded;
    }

    let probe: String = probe.chars().filter(|character| !is_ignored_in_scheme(*character)).collect();

    let mut leading = probe.chars();

    if matches!(leading.next(), Some('/' | '\\')) && matches!(leading.next(), Some('/' | '\\')) {
        return schemes.contains(&"https") || schemes.contains(&"http");
    }

    let before = probe.split(['/', '?', '#']).next().unwrap_or_default();

    let Some((scheme, _)) = before.split_once(':') else {
        return true;
    };

    let scheme = scheme.to_ascii_lowercase();
    let valid = scheme.chars().next().is_some_and(|first| first.is_ascii_lowercase())
        && scheme.chars().all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || matches!(character, '+' | '.' | '-'));

    valid && schemes.contains(&scheme.as_str())
}

/// Symfony's `UrlSanitizer::sanitize()` for `href`/`src` inside sanitised HTML.
fn sanitize_attribute_url(value: &str, schemes: &[&str]) -> Option<String> {
    if value.is_empty() || value.contains('\\') {
        return None;
    }

    let lower = value.to_ascii_lowercase();

    for prefix in ["http:", "https:", "ftp:", "ws:", "wss:"] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            let mut characters = rest.chars();

            if !(characters.next() == Some('/') && characters.next() == Some('/') && characters.next().is_some_and(|character| character != '/')) {
                return None;
            }
        }
    }

    if lower.starts_with("///") {
        return None;
    }

    if value.chars().any(|character| matches!(character, '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | '\u{85}' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}'..='\u{202f}' | '\u{205f}' | '\u{2066}'..='\u{2069}' | '\u{3000}' | '\u{feff}'))
        || value.starts_with(' ')
    {
        return None;
    }

    let value = value.replace(' ', "%20");
    let scheme_end = value.find(':').filter(|index| !value[..*index].contains(['/', '?', '#']));

    match scheme_end {
        Some(index) => {
            let scheme = value[..index].to_ascii_lowercase();

            if !scheme.chars().next().is_some_and(|first| first.is_ascii_alphabetic()) || !schemes.contains(&scheme.as_str()) {
                return None;
            }

            let hostless = matches!(scheme.as_str(), "blob" | "chrome" | "data" | "file" | "geo" | "mailto" | "maps" | "tel" | "sms");
            let rest = &value[index + 1..];

            if !hostless {
                let host = rest.strip_prefix("//").map(|authority| authority.split(['/', '?', '#']).next().unwrap_or_default());

                if host.is_none_or(str::is_empty) {
                    return None;
                }
            }

            Some(format!("{scheme}{}", &value[index..]))
        }
        None => Some(value),
    }
}

// ---------------------------------------------------------------- sanitiser

const GLOBAL_ATTRIBUTES: &[&str] = &["title", "lang", "dir", "class"];

/// The allowed elements and their own attributes (`Html::defaultSanitizerConfig()`).
fn allowed_attributes(element: &str) -> Option<&'static [&'static str]> {
    const ALIGNED: &[&str] = &["style"];
    const COLOURED: &[&str] = &["style", "data-color"];

    Some(match element {
        "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => ALIGNED,
        "br" | "hr" | "pre" | "code" | "kbd" | "samp" | "var" | "strong" | "b" | "em" | "i" | "u" | "s" | "strike" | "sub" | "sup" | "small" | "abbr" | "cite" | "dfn" | "bdi" | "bdo" | "wbr"
        | "ul" | "dl" | "dt" | "dd" | "figure" | "figcaption" | "table" | "caption" | "thead" | "tbody" | "tfoot" | "tr" | "summary" => &[],
        "div" => &["data-type", "data-id", "data-config"],
        "span" => &["data-type", "data-id", "data-label", "style", "data-color"],
        "blockquote" | "q" => &["cite"],
        "del" | "ins" => &["cite", "datetime"],
        "mark" => COLOURED,
        "time" => &["datetime"],
        "ol" => &["start", "reversed", "type"],
        "li" => &["value"],
        "a" => &["href", "target", "hreflang"],
        "img" => &["src", "alt", "width", "height", "loading"],
        "colgroup" | "col" => &["span"],
        "th" => &["colspan", "rowspan", "scope", "headers", "abbr", "style"],
        "td" => &["colspan", "rowspan", "headers", "style"],
        "details" => &["open", "data-type"],
        _ => return None,
    })
}

const VOID_ELEMENTS: &[&str] = &["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"];
const RAW_TEXT_ELEMENTS: &[&str] = &["script", "style", "textarea", "title", "xmp", "iframe", "noembed", "noframes", "noscript", "plaintext"];

enum Node {
    Text(String),
    Element { name: String, attributes: Vec<(String, String)>, children: Vec<Node> },
}

/// `Html::sanitize()`: keeps the allowed elements and attributes, drops everything else
/// (with its content), checks URLs, and adds `rel="noopener noreferrer nofollow"` to links.
pub fn sanitize(html: &str) -> String {
    if html.trim().is_empty() {
        return String::new();
    }

    if !html.contains(['<', '&']) {
        return html.to_owned();
    }

    sanitize_with_link_schemes(html, ALLOWED_URL_SCHEMES)
}

/// [`sanitize`] with other schemes allowed in links (a rich editor's `linkProtocols`).
pub fn sanitize_with_link_schemes(html: &str, schemes: &[&str]) -> String {
    if html.trim().is_empty() {
        return String::new();
    }

    if !html.contains(['<', '&']) {
        return html.to_owned();
    }

    let mut out = String::new();

    for node in parse(html) {
        render(&node, schemes, &mut out);
    }

    out
}

/// Tokenises markup into a tree: tags, attributes, text and raw-text elements. Comments,
/// doctypes and processing instructions are dropped; unclosed elements close at the end.
fn parse(html: &str) -> Vec<Node> {
    struct Open {
        name: String,
        attributes: Vec<(String, String)>,
        children: Vec<Node>,
    }

    fn close(stack: &mut Vec<Open>, root: &mut Vec<Node>) {
        if let Some(open) = stack.pop() {
            let node = Node::Element { name: open.name, attributes: open.attributes, children: open.children };

            match stack.last_mut() {
                Some(parent) => parent.children.push(node),
                None => root.push(node),
            }
        }
    }

    fn push(stack: &mut [Open], root: &mut Vec<Node>, node: Node) {
        match stack.last_mut() {
            Some(parent) => parent.children.push(node),
            None => root.push(node),
        }
    }

    let mut root = Vec::new();
    let mut stack: Vec<Open> = Vec::new();
    let bytes = html.as_bytes();
    let mut position = 0;
    let mut text_start = 0;

    while position < bytes.len() {
        if bytes[position] != b'<' {
            position += 1;
            continue;
        }

        let rest = &html[position..];
        let next = rest.as_bytes().get(1).copied();
        let is_tag = matches!(next, Some(b'a'..=b'z' | b'A'..=b'Z' | b'/' | b'!' | b'?'));

        if !is_tag {
            position += 1;
            continue;
        }

        if position > text_start {
            push(&mut stack, &mut root, Node::Text(decode_entities(&html[text_start..position])));
        }

        if let Some(comment) = rest.strip_prefix("<!--") {
            position += comment.find("-->").map_or(rest.len(), |end| end + 7);
            text_start = position;
            continue;
        }

        if matches!(next, Some(b'!' | b'?')) {
            position += rest.find('>').map_or(rest.len(), |end| end + 1);
            text_start = position;
            continue;
        }

        let Some((tag, consumed)) = parse_tag(rest) else {
            // A lone `<`: text.
            position += 1;
            continue;
        };

        position += consumed;
        text_start = position;

        match tag {
            Tag::End(name) => {
                if let Some(index) = stack.iter().rposition(|open| open.name == name) {
                    while stack.len() > index {
                        close(&mut stack, &mut root);
                    }
                }
            }
            Tag::Start(name, attributes, self_closing) => {
                // HTML5 puts a `tr` written straight in a `table` into an implied `tbody`.
                if name == "tr" && stack.last().is_some_and(|open| open.name == "table") {
                    stack.push(Open { name: "tbody".into(), attributes: Vec::new(), children: Vec::new() });
                }

                if RAW_TEXT_ELEMENTS.contains(&name.as_str()) {
                    let closing = format!("</{name}");
                    let lower = html[position..].to_ascii_lowercase();
                    let end = lower.find(&closing).unwrap_or(lower.len());
                    let text = html[position..position + end].to_owned();
                    position += end;
                    position += html[position..].find('>').map_or(html.len() - position, |end| end + 1);
                    text_start = position;
                    push(&mut stack, &mut root, Node::Element { name, attributes, children: vec![Node::Text(text)] });
                } else if self_closing || VOID_ELEMENTS.contains(&name.as_str()) {
                    push(&mut stack, &mut root, Node::Element { name, attributes, children: Vec::new() });
                } else {
                    stack.push(Open { name, attributes, children: Vec::new() });
                }
            }
        }
    }

    if text_start < html.len() {
        push(&mut stack, &mut root, Node::Text(decode_entities(&html[text_start..])));
    }

    while !stack.is_empty() {
        close(&mut stack, &mut root);
    }

    root
}

enum Tag {
    Start(String, Vec<(String, String)>, bool),
    End(String),
}

/// Parses `<name attr="v" …>` or `</name>` at the start of `input`; returns the tag and the
/// bytes consumed.
fn parse_tag(input: &str) -> Option<(Tag, usize)> {
    let bytes = input.as_bytes();
    let closing = bytes.get(1) == Some(&b'/');
    let mut index = if closing { 2 } else { 1 };
    let name_start = index;

    while index < bytes.len() && !bytes[index].is_ascii_whitespace() && bytes[index] != b'>' && bytes[index] != b'/' {
        index += 1;
    }

    let name = input[name_start..index].to_ascii_lowercase();

    if name.is_empty() {
        return None;
    }

    if closing {
        let end = input[index..].find('>').map_or(input.len(), |end| index + end + 1);

        return Some((Tag::End(name), end));
    }

    let mut attributes = Vec::new();
    let mut self_closing = false;

    loop {
        while index < bytes.len() && (bytes[index].is_ascii_whitespace() || bytes[index] == b'/') {
            if bytes[index] == b'/' && bytes.get(index + 1) == Some(&b'>') {
                self_closing = true;
            }

            index += 1;
        }

        if index >= bytes.len() {
            return Some((Tag::Start(name, attributes, self_closing), bytes.len()));
        }

        if bytes[index] == b'>' {
            return Some((Tag::Start(name, attributes, self_closing), index + 1));
        }

        let attribute_start = index;

        while index < bytes.len() && !bytes[index].is_ascii_whitespace() && !matches!(bytes[index], b'=' | b'>' | b'/') {
            index += 1;
        }

        let attribute = input[attribute_start..index].to_ascii_lowercase();

        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }

        let mut value = String::new();

        if bytes.get(index) == Some(&b'=') {
            index += 1;

            while index < bytes.len() && bytes[index].is_ascii_whitespace() {
                index += 1;
            }

            match bytes.get(index) {
                Some(quote @ (b'"' | b'\'')) => {
                    let end = input[index + 1..].find(*quote as char).map_or(input.len(), |end| index + 1 + end);
                    value = input[index + 1..end].to_owned();
                    index = (end + 1).min(input.len());
                }
                _ => {
                    let start = index;

                    while index < bytes.len() && !bytes[index].is_ascii_whitespace() && bytes[index] != b'>' {
                        index += 1;
                    }

                    value = input[start..index].to_owned();
                }
            }
        }

        if !attribute.is_empty() && !attributes.iter().any(|(existing, _): &(String, String)| *existing == attribute) {
            attributes.push((attribute, decode_entities(&value)));
        }
    }
}

fn render(node: &Node, schemes: &[&str], out: &mut String) {
    match node {
        Node::Text(text) => out.push_str(&encode(text)),
        Node::Element { name, attributes, children } => {
            let Some(own) = allowed_attributes(name) else {
                // Not allowed (`script`, unknown elements): dropped with its content.
                return;
            };

            out.push('<');
            out.push_str(name);

            let mut kept: Vec<(String, String)> = Vec::new();

            for (attribute, value) in attributes {
                if !GLOBAL_ATTRIBUTES.contains(&attribute.as_str()) && !own.contains(&attribute.as_str()) {
                    continue;
                }

                if let Some(value) = sanitize_attribute(name, attribute, value, schemes) {
                    kept.push((attribute.clone(), value));
                }
            }

            if name == "a" {
                kept.retain(|(attribute, _)| attribute != "rel");
                kept.push(("rel".into(), "noopener noreferrer nofollow".into()));
            }

            for (attribute, value) in &kept {
                out.push(' ');
                out.push_str(&encode(attribute));
                out.push_str("=\"");
                out.push_str(&encode(value));
                out.push('"');
            }

            if VOID_ELEMENTS.contains(&name.as_str()) {
                out.push_str(" />");
                return;
            }

            out.push('>');

            for child in children {
                render(child, schemes, out);
            }

            out.push_str("</");
            out.push_str(name);
            out.push('>');
        }
    }
}

fn sanitize_attribute(element: &str, attribute: &str, value: &str, schemes: &[&str]) -> Option<String> {
    match attribute {
        "href" if element == "a" => sanitize_attribute_url(value, schemes),
        "cite" => sanitize_attribute_url(value, ALLOWED_URL_SCHEMES),
        "src" => {
            let value = sanitize_attribute_url(value, &["http", "https", "data"])?;
            let lower = value.trim_start().to_ascii_lowercase();

            if lower.starts_with("data:") {
                let image = ["png", "jpg", "jpeg", "gif", "webp", "avif", "bmp", "svg+xml"]
                    .iter()
                    .any(|kind| lower.strip_prefix("data:image/").and_then(|rest| rest.strip_prefix(kind)).is_some_and(|rest| rest.starts_with([';', ','])));

                return image.then_some(value);
            }

            Some(value)
        }
        "class" => {
            let tokens: Vec<&str> = value
                .split_whitespace()
                .filter(|token| {
                    token
                        .strip_prefix("alfakit-")
                        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-'))
                        || token.strip_prefix("language-").is_some_and(|rest| !rest.is_empty() && rest.chars().all(|character| character.is_alphanumeric() || matches!(character, '_' | '+' | '-')))
                })
                .collect();

            (!tokens.is_empty()).then(|| tokens.join(" "))
        }
        "style" => {
            let mut kept: Vec<(String, String)> = Vec::new();

            for declaration in value.split(';') {
                let Some((property, property_value)) = declaration.split_once(':') else { continue };
                let property = property.trim().to_ascii_lowercase();
                let property_value = property_value.trim();
                let allowed = match property.as_str() {
                    "color" | "background-color" => is_safe_color(property_value),
                    "text-align" => ["start", "end", "center", "justify", "left", "right"].contains(&property_value.to_ascii_lowercase().as_str()),
                    _ => false,
                };

                if allowed {
                    let property_value = if property == "text-align" { property_value.to_ascii_lowercase() } else { property_value.to_owned() };
                    kept.retain(|(existing, _)| *existing != property);
                    kept.push((property, property_value));
                }
            }

            (!kept.is_empty()).then(|| kept.iter().map(|(property, value)| format!("{property}: {value}")).collect::<Vec<_>>().join("; "))
        }
        "data-color" => is_safe_color(value).then(|| value.trim().to_owned()),
        "width" | "height" if element == "img" => {
            let value = value.trim().to_ascii_lowercase();
            let number = value.strip_suffix("px").unwrap_or(&value);
            let integer = number.split('.').next().unwrap_or_default();

            if !integer.is_empty()
                && integer.len() <= 5
                && integer.chars().all(|character| character.is_ascii_digit())
                && number[integer.len()..].strip_prefix('.').is_none_or(|fraction| !fraction.is_empty() && fraction.chars().all(|character| character.is_ascii_digit()))
            {
                let pixels: u32 = integer.parse().ok()?;
                return (pixels > 0 && pixels <= 10_000).then(|| pixels.to_string());
            }

            let percent = value.strip_suffix('%')?;
            let percent: u32 = (percent.len() <= 3).then(|| percent.parse().ok()).flatten()?;

            (percent > 0 && percent <= 100).then(|| format!("{percent}%"))
        }
        "target" => Some(if ["", "_blank", "_self", "_parent", "_top"].contains(&value.to_ascii_lowercase().as_str()) { value.to_owned() } else { "_blank".to_owned() }),
        _ => Some(value.to_owned()),
    }
}

/// `Html::isSafeColor()`: hex, `rgb()`/`hsl()` with plain numbers, or a colour keyword.
pub fn is_safe_color(color: &str) -> bool {
    let color = color.trim();

    if let Some(hex) = color.strip_prefix('#') {
        return matches!(hex.len(), 3 | 4 | 6 | 8) && hex.chars().all(|character| character.is_ascii_hexdigit());
    }

    let lower = color.to_ascii_lowercase();

    for function in ["rgba(", "rgb(", "hsla(", "hsl("] {
        if let Some(arguments) = lower.strip_prefix(function).and_then(|rest| rest.strip_suffix(')')) {
            return !arguments.is_empty() && arguments.len() <= 60 && arguments.chars().all(|character| character.is_ascii_digit() || " .%,/deg+-".contains(character));
        }
    }

    (3..=20).contains(&color.len()) && color.chars().all(|character| character.is_ascii_alphabetic())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_tags_like_php() {
        assert_eq!(strip_tags("  <p>Hello <strong>world</strong></p><!-- note -->\n"), "Hello world");
        assert_eq!(strip_tags("a &lt; b <br/>c"), "a &lt; b c");
        assert_eq!(strip_tags("cut <p"), "cut");
    }

    #[test]
    fn sanitises_like_symfony() {
        assert_eq!(sanitize(r#"<p onclick="x()">Hi</p><script>alert(1)</script>"#), "<p>Hi</p>");
        assert_eq!(
            sanitize(r#"<p onclick="x()">Hi <script>alert(1)</script><a href="javascript:alert(1)">j</a> <a href="https://e.com" target="_blank">e</a></p>"#),
            r#"<p>Hi <a rel="noopener noreferrer nofollow">j</a> <a href="https://e.com" target="_blank" rel="noopener noreferrer nofollow">e</a></p>"#
        );
        assert_eq!(sanitize("a & b"), "a &amp; b");
        assert_eq!(sanitize("<br>"), "<br />");
    }

    #[test]
    fn checks_urls() {
        assert_eq!(sanitize_url("java&#x09;script&colon;alert(1)"), None);
        assert_eq!(sanitize_url("//cdn.example.com/x").as_deref(), Some("//cdn.example.com/x"));
        assert_eq!(sanitize_url("data:text/html,<b>x</b>"), None);
        assert_eq!(sanitize_url("x?y:z").as_deref(), Some("x?y:z"));
        assert_eq!(sanitize_url("   "), None);
        assert_eq!(sanitize_url("日本/ページ").as_deref(), Some("日本/ページ"));
        assert_eq!(sanitize_url("😀:x"), None);
    }
}
