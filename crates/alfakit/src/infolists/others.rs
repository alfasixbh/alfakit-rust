//! The other entries: icons, images, colours, key-value maps, code and custom views.

use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::entry::{Dynamic, EntryBase, Item, is_blank};
use super::text::{EnumCase, scalar_text, truthy};
use crate::component::Container;
use crate::entry_methods;
use crate::layout::{Spec, flag};
use crate::scope::Scope;

fn spec(kind: &'static str, kebab: &'static str) -> Spec {
    Spec { kind, kebab, default_columns: json!({ "default": 1 }) }
}

// ---------------------------------------------------------------- IconEntry

/// The state as an icon: a boolean's check or cross, an enum case's icon, or the icon named
/// by the state.
pub struct IconEntry {
    pub(crate) entry: EntryBase,
    boolean: bool,
    true_icon: Option<String>,
    false_icon: Option<String>,
    true_color: Option<String>,
    false_color: Option<String>,
    icon: Option<Dynamic>,
    color: Option<Dynamic>,
    size: Option<String>,
    enum_cases: Option<Vec<EnumCase>>,
}

entry_methods!(IconEntry);

impl IconEntry {
    /// A new component (PHP's `make()`).
    pub fn make(name: impl Into<String>) -> Self {
        Self { entry: EntryBase::new(name), boolean: false, true_icon: None, false_icon: None, true_color: None, false_color: None, icon: None, color: None, size: None, enum_cases: None }
    }

    /// A check (`circle-check`, success) or a cross (`circle-x`, danger).
    #[must_use]
    pub fn boolean(mut self) -> Self {
        self.boolean = true;
        self
    }

    /// PHP's `trueIcon()`.
    #[must_use]
    pub fn true_icon(mut self, icon: impl Into<String>) -> Self {
        self.true_icon = Some(icon.into());
        self
    }

    /// PHP's `falseIcon()`.
    #[must_use]
    pub fn false_icon(mut self, icon: impl Into<String>) -> Self {
        self.false_icon = Some(icon.into());
        self
    }

    /// PHP's `trueColor()`.
    #[must_use]
    pub fn true_color(mut self, color: impl Into<String>) -> Self {
        self.true_color = Some(color.into());
        self
    }

    /// PHP's `falseColor()`.
    #[must_use]
    pub fn false_color(mut self, color: impl Into<String>) -> Self {
        self.false_color = Some(color.into());
        self
    }

    /// PHP's `icon()`.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<Dynamic>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// PHP's `color()`.
    #[must_use]
    pub fn color(mut self, color: impl Into<Dynamic>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// `xs`, `sm`, `md`, `lg`, `xl`, `2xl`.
    #[must_use]
    pub fn size(mut self, size: impl Into<String>) -> Self {
        self.size = Some(size.into());
        self
    }

    /// The state is one of these cases: their icon and colour.
    #[must_use]
    pub fn enum_cases(mut self, cases: Vec<EnumCase>) -> Self {
        self.enum_cases = Some(cases);
        self
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        let state = self.entry.raw_state(scope, container);
        let item = Item { state: &state, record: scope.record.as_ref(), related: None, scope };
        let evaluate = |option: &Option<Dynamic>| match option {
            Some(Dynamic::Fixed(value)) => Some(value.clone()),
            Some(Dynamic::Using(callback)) => callback(&item),
            None => None,
        };

        let (icon, color) = if self.boolean {
            let on = truthy(&state);
            (
                Some(if on { self.true_icon.clone().unwrap_or_else(|| "circle-check".into()) } else { self.false_icon.clone().unwrap_or_else(|| "circle-x".into()) }),
                Some(if on { self.true_color.clone().unwrap_or_else(|| "success".into()) } else { self.false_color.clone().unwrap_or_else(|| "danger".into()) }),
            )
        } else {
            let case = self.enum_cases.as_ref().and_then(|cases| cases.iter().find(|case| scalar_text(&case.value).is_some() && scalar_text(&case.value) == scalar_text(&state)));
            let icon = evaluate(&self.icon).or_else(|| case.map_or_else(|| state.as_str().map(str::to_owned), |case| case.icon.clone()));
            let color = evaluate(&self.color).or_else(|| case.and_then(|case| case.color.clone()));
            (icon, color)
        };

        let props = vec![("icon", json!(icon.map(|icon| crate::icons::resolve(&icon)))), ("color", json!(color)), ("size", json!(self.size))];
        let formatted = if self.boolean { Value::Bool(truthy(&state)) } else { state.clone() };
        let url = json!(self.entry.url(&item));

        self.entry.render(&spec("IconEntry", "icon-entry"), scope, container, props, formatted, url)
    }
}

// ---------------------------------------------------------------- ImageEntry

type UrlFn = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;
type AltFn = Arc<dyn Fn(Option<&str>) -> Option<String> + Send + Sync>;

/// Images from paths (on the public disk) or URLs.
pub struct ImageEntry {
    pub(crate) entry: EntryBase,
    base_url: String,
    image_url: Option<UrlFn>,
    circular: bool,
    square: bool,
    size: Option<Value>,
    height: Option<Value>,
    width: Option<Value>,
    default_image_url: Option<String>,
    stacked: bool,
    limit: Option<u32>,
    alt: Option<String>,
    alt_using: Option<AltFn>,
    limited_remaining_text: Option<bool>,
    limited_remaining_text_size: Option<String>,
    ring: Option<i64>,
    overlap: Option<i64>,
    extra_img_attributes: Map<String, Value>,
}

entry_methods!(ImageEntry);

impl ImageEntry {
    /// A new component (PHP's `make()`).
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            entry: EntryBase::new(name),
            base_url: "/storage".into(),
            image_url: None,
            circular: false,
            square: false,
            size: None,
            height: None,
            width: None,
            default_image_url: None,
            stacked: false,
            limit: None,
            alt: None,
            alt_using: None,
            limited_remaining_text: None,
            limited_remaining_text_size: None,
            ring: None,
            overlap: None,
            extra_img_attributes: Map::new(),
        }
    }

    /// Where stored paths are served from (the public disk's URL, `/storage` by default).
    #[must_use]
    pub fn base_url(mut self, url: impl Into<String>) -> Self {
        self.base_url = url.into().trim_end_matches('/').to_owned();
        self
    }

    /// The URL of a stored path, for other disks or signed URLs (`None` drops the image).
    #[must_use]
    pub fn image_url_using(mut self, url: impl Fn(&str) -> Option<String> + Send + Sync + 'static) -> Self {
        self.image_url = Some(Arc::new(url));
        self
    }

    /// PHP's `circular()`.
    #[must_use]
    pub fn circular(mut self) -> Self {
        self.circular = true;
        self
    }

    /// PHP's `square()`.
    #[must_use]
    pub fn square(mut self) -> Self {
        self.square = true;
        self
    }

    /// Pixels (a number) or a CSS length.
    #[must_use]
    pub fn image_size(mut self, size: impl Into<Value>) -> Self {
        self.size = Some(size.into());
        self
    }

    /// PHP's `imageHeight()`.
    #[must_use]
    pub fn image_height(mut self, height: impl Into<Value>) -> Self {
        self.height = Some(height.into());
        self
    }

    /// PHP's `imageWidth()`.
    #[must_use]
    pub fn image_width(mut self, width: impl Into<Value>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// Shown when there is no image.
    #[must_use]
    pub fn default_image_url(mut self, url: impl Into<String>) -> Self {
        self.default_image_url = Some(url.into());
        self
    }

    /// The images overlap.
    #[must_use]
    pub fn stacked(mut self) -> Self {
        self.stacked = true;
        self
    }

    /// At most `limit` images.
    #[must_use]
    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }

    /// "+N" after the limited images, in a text size.
    #[must_use]
    pub fn limited_remaining_text(mut self, shown: bool, size: Option<&str>) -> Self {
        self.limited_remaining_text = Some(shown);
        self.limited_remaining_text_size = size.map(str::to_owned);
        self
    }

    /// The ring around stacked images (0–8 px).
    #[must_use]
    pub fn ring(mut self, ring: i64) -> Self {
        self.ring = Some(ring);
        self
    }

    /// How far stacked images overlap (0–8).
    #[must_use]
    pub fn overlap(mut self, overlap: i64) -> Self {
        self.overlap = Some(overlap);
        self
    }

    /// PHP's `alt()`.
    #[must_use]
    pub fn alt(mut self, alt: impl Into<String>) -> Self {
        self.alt = Some(alt.into());
        self
    }

    /// An alt text per image, from its stored path (`None` for a default image).
    #[must_use]
    pub fn alt_using(mut self, alt: impl Fn(Option<&str>) -> Option<String> + Send + Sync + 'static) -> Self {
        self.alt_using = Some(Arc::new(alt));
        self
    }

    /// Attributes of each `<img>`; `merge` adds to those set before.
    #[must_use]
    pub fn extra_img_attributes(mut self, attributes: Value, merge: bool) -> Self {
        if !merge {
            self.extra_img_attributes.clear();
        }

        if let Value::Object(attributes) = attributes {
            self.extra_img_attributes.extend(attributes);
        }
        self
    }

    fn url_of(&self, path: &str) -> Option<String> {
        if path.trim().is_empty() {
            return None;
        }

        if let Some(image_url) = &self.image_url {
            return image_url(path);
        }

        if path.starts_with("http://") || path.starts_with("https://") {
            return Some(path.to_owned());
        }

        Some(format!("{}/{}", self.base_url, path.trim_start_matches('/')))
    }

    /// The images' URLs and the stored path each comes from.
    fn images(&self, state: &Value) -> (Vec<String>, Vec<Option<String>>) {
        let paths: Vec<Value> = match state {
            Value::Array(items) => items.clone(),
            Value::Object(map) => map.values().cloned().collect(),
            other => vec![other.clone()],
        };

        let mut urls = Vec::new();
        let mut sources = Vec::new();

        for path in paths.iter().filter(|path| !is_blank(path)) {
            if let Some(url) = path.as_str().and_then(|path| self.url_of(path)) {
                urls.push(url);
                sources.push(path.as_str().map(str::to_owned));
            }
        }

        if urls.is_empty()
            && let Some(default) = &self.default_image_url
        {
            urls.push(default.clone());
            sources.push(None);
        }

        (urls, sources)
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        let state = self.entry.raw_state(scope, container);
        let (urls, sources) = self.images(&state);

        let (alt, alts) = match (&self.alt, &self.alt_using) {
            (Some(alt), _) => (Some(alt.clone()), None),
            (None, Some(alt_using)) if !sources.is_empty() => {
                let alts: Vec<Option<String>> = sources.iter().map(|source| alt_using(source.as_deref())).collect();
                let first = alts[0].clone().unwrap_or_default();

                if alts.iter().all(|alt| alt.clone().unwrap_or_default() == first) { (alts[0].clone(), None) } else { (None, Some(alts)) }
            }
            _ => (None, None),
        };

        let props = vec![
            ("circular", flag(self.circular)),
            ("square", flag(self.square)),
            ("size", self.size.clone().unwrap_or(Value::Null)),
            ("height", self.height.clone().unwrap_or(Value::Null)),
            ("width", self.width.clone().unwrap_or(Value::Null)),
            ("stacked", flag(self.stacked)),
            ("limit", json!(self.limit)),
            ("limitedRemainingText", json!(self.limited_remaining_text)),
            ("limitedRemainingTextSize", json!(self.limited_remaining_text_size)),
            ("alt", json!(alt)),
            ("alts", json!(alts)),
            ("ring", json!(self.ring.map(|ring| ring.clamp(0, 8)))),
            ("overlap", json!(self.overlap.map(|overlap| overlap.clamp(0, 8)))),
            ("extraImgAttributes", if self.extra_img_attributes.is_empty() { Value::Null } else { Value::Object(self.extra_img_attributes.clone()) }),
        ];

        let item = Item { state: &state, record: scope.record.as_ref(), related: None, scope };
        let url = json!(self.entry.url(&item));

        self.entry.render(&spec("ImageEntry", "image-entry"), scope, container, props, json!(urls), url)
    }
}

// ---------------------------------------------------------------- ColorEntry

/// A colour swatch (only safe CSS colours are sent).
pub struct ColorEntry {
    pub(crate) entry: EntryBase,
    size: Option<String>,
    copyable: bool,
    copy_message: Option<String>,
    copy_message_duration: Option<u64>,
}

entry_methods!(ColorEntry);

/// `CssColor::sanitize()`: hex, CSS colour functions with plain arguments, or a keyword.
pub fn sanitize_css_color(color: &Value) -> Option<String> {
    let color = color.as_str()?.trim();
    let lower = color.to_ascii_lowercase();

    if let Some(hex) = lower.strip_prefix('#') {
        return (matches!(hex.len(), 3 | 4 | 6 | 8) && hex.chars().all(|character| character.is_ascii_hexdigit())).then(|| color.to_owned());
    }

    for function in ["rgba", "rgb", "hsla", "hsl", "hwb", "lab", "lch", "oklab", "oklch"] {
        let Some(arguments) = lower.strip_prefix(function).and_then(|rest| rest.strip_prefix('(')).and_then(|rest| rest.strip_suffix(')')) else { continue };

        let valid = (1..=80).contains(&arguments.len())
            && arguments.split(|character: char| character.is_whitespace() || character == ',' || character == '/').filter(|part| !part.is_empty()).all(|part| {
                part == "none"
                    || ["%", "deg", "rad", "turn", "grad", ""].iter().any(|unit| {
                        part.strip_suffix(unit).is_some_and(|number| !number.is_empty() && number.chars().all(|character| character.is_ascii_digit() || matches!(character, '.' | '+' | '-')))
                    })
            });

        return valid.then(|| color.to_owned());
    }

    ((3..=20).contains(&color.len()) && color.chars().all(|character| character.is_ascii_alphabetic())).then(|| color.to_owned())
}

impl ColorEntry {
    /// A new component (PHP's `make()`).
    pub fn make(name: impl Into<String>) -> Self {
        Self { entry: EntryBase::new(name), size: None, copyable: false, copy_message: None, copy_message_duration: None }
    }

    /// PHP's `size()`.
    #[must_use]
    pub fn size(mut self, size: impl Into<String>) -> Self {
        self.size = Some(size.into());
        self
    }

    /// PHP's `copyable()`.
    #[must_use]
    pub fn copyable(mut self) -> Self {
        self.copyable = true;
        self
    }

    /// PHP's `copyMessage()`.
    #[must_use]
    pub fn copy_message(mut self, message: impl Into<String>) -> Self {
        self.copy_message = Some(message.into());
        self
    }

    /// PHP's `copyMessageDuration()`.
    #[must_use]
    pub fn copy_message_duration(mut self, milliseconds: u64) -> Self {
        self.copy_message_duration = Some(milliseconds);
        self
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        let state = self.entry.raw_state(scope, container);
        let formatted = match &state {
            Value::Array(items) => Value::Array(items.iter().filter_map(sanitize_css_color).map(Value::String).collect()),
            Value::Null => Value::Null,
            other => json!(sanitize_css_color(other)),
        };

        let props = vec![
            ("size", json!(self.size)),
            ("copyable", flag(self.copyable)),
            ("copyMessage", json!(self.copy_message)),
            ("copyMessageDuration", json!(self.copy_message_duration)),
        ];

        let item = Item { state: &state, record: scope.record.as_ref(), related: None, scope };
        let url = json!(self.entry.url(&item));

        self.entry.render(&spec("ColorEntry", "color-entry"), scope, container, props, formatted, url)
    }
}

// ---------------------------------------------------------------- KeyValueEntry

/// A map shown as a two-column table.
pub struct KeyValueEntry {
    pub(crate) entry: EntryBase,
    key_label: Option<String>,
    value_label: Option<String>,
}

entry_methods!(KeyValueEntry);

impl KeyValueEntry {
    /// A new component (PHP's `make()`).
    pub fn make(name: impl Into<String>) -> Self {
        Self { entry: EntryBase::new(name), key_label: None, value_label: None }
    }

    /// PHP's `keyLabel()`.
    #[must_use]
    pub fn key_label(mut self, label: impl Into<String>) -> Self {
        self.key_label = Some(label.into());
        self
    }

    /// PHP's `valueLabel()`.
    #[must_use]
    pub fn value_label(mut self, label: impl Into<String>) -> Self {
        self.value_label = Some(label.into());
        self
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        let state = self.entry.raw_state(scope, container);
        let formatted = match state {
            Value::Object(_) | Value::Array(_) => state.clone(),
            _ => json!([]),
        };
        let locale = scope.formatting.locale_data();
        let props = vec![("keyLabel", json!(self.key_label.as_deref().unwrap_or(locale.key_label))), ("valueLabel", json!(self.value_label.as_deref().unwrap_or(locale.value_label)))];

        let item = Item { state: &state, record: scope.record.as_ref(), related: None, scope };
        let url = json!(self.entry.url(&item));

        self.entry.render(&spec("KeyValueEntry", "key-value-entry"), scope, container, props, formatted, url)
    }
}

// ---------------------------------------------------------------- CodeEntry

/// Code with syntax highlighting; arrays and objects are shown as pretty JSON.
pub struct CodeEntry {
    pub(crate) entry: EntryBase,
    grammar: Option<String>,
    light_theme: Option<String>,
    dark_theme: Option<String>,
    copyable: bool,
    copy_message: Option<String>,
    copy_message_duration: Option<u64>,
    pretty_json: bool,
}

entry_methods!(CodeEntry);

impl CodeEntry {
    /// A new component (PHP's `make()`).
    pub fn make(name: impl Into<String>) -> Self {
        Self { entry: EntryBase::new(name), grammar: None, light_theme: None, dark_theme: None, copyable: false, copy_message: None, copy_message_duration: None, pretty_json: true }
    }

    /// The language (`php`, `json`, `markdown`…); JSON for arrays and objects by default.
    #[must_use]
    pub fn grammar(mut self, grammar: impl Into<String>) -> Self {
        self.grammar = Some(grammar.into().to_lowercase());
        self
    }

    /// PHP's `lightTheme()`.
    #[must_use]
    pub fn light_theme(mut self, theme: impl Into<String>) -> Self {
        self.light_theme = Some(theme.into());
        self
    }

    /// PHP's `darkTheme()`.
    #[must_use]
    pub fn dark_theme(mut self, theme: impl Into<String>) -> Self {
        self.dark_theme = Some(theme.into());
        self
    }

    /// PHP's `copyable()`.
    #[must_use]
    pub fn copyable(mut self) -> Self {
        self.copyable = true;
        self
    }

    /// PHP's `copyMessage()`.
    #[must_use]
    pub fn copy_message(mut self, message: impl Into<String>) -> Self {
        self.copy_message = Some(message.into());
        self
    }

    /// PHP's `copyMessageDuration()`.
    #[must_use]
    pub fn copy_message_duration(mut self, milliseconds: u64) -> Self {
        self.copy_message_duration = Some(milliseconds);
        self
    }

    /// `jsonFlags(0)`: compact JSON with escaped slashes and Unicode, as PHP's default.
    #[must_use]
    pub fn compact_json(mut self) -> Self {
        self.pretty_json = false;
        self
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        let state = self.entry.raw_state(scope, container);
        let structured = state.is_array() || state.is_object();
        let formatted = if is_blank(&state) && !structured {
            Value::Null
        } else if structured {
            json!(if self.pretty_json { php_pretty_json(&state, 0) } else { php_compact_json(&state) })
        } else {
            json!(scalar_text(&state))
        };

        let props = vec![
            ("grammar", json!(self.grammar.clone().or_else(|| structured.then(|| "json".to_owned())))),
            ("lightTheme", json!(self.light_theme)),
            ("darkTheme", json!(self.dark_theme)),
            ("copyable", flag(self.copyable)),
            ("copyMessage", json!(self.copy_message)),
            ("copyMessageDuration", json!(self.copy_message_duration)),
        ];

        let item = Item { state: &state, record: scope.record.as_ref(), related: None, scope };
        let url = json!(self.entry.url(&item));

        self.entry.render(&spec("CodeEntry", "code-entry"), scope, container, props, formatted, url)
    }
}

/// `json_encode($value, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE)`.
fn php_pretty_json(value: &Value, depth: usize) -> String {
    let indent = "    ".repeat(depth + 1);
    let close = "    ".repeat(depth);

    match value {
        Value::Array(items) if items.is_empty() => "[]".into(),
        Value::Object(map) if map.is_empty() => "{}".into(),
        Value::Array(items) => format!("[\n{}\n{close}]", items.iter().map(|item| format!("{indent}{}", php_pretty_json(item, depth + 1))).collect::<Vec<_>>().join(",\n")),
        Value::Object(map) => format!(
            "{{\n{}\n{close}}}",
            map.iter().map(|(key, item)| format!("{indent}{}: {}", serde_json::to_string(key).unwrap_or_default(), php_pretty_json(item, depth + 1))).collect::<Vec<_>>().join(",\n")
        ),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

/// `json_encode($value)`: slashes and non-ASCII escaped.
fn php_compact_json(value: &Value) -> String {
    let text = serde_json::to_string(value).unwrap_or_default();
    let mut out = String::with_capacity(text.len());

    for character in text.chars() {
        match character {
            '/' => out.push_str("\\/"),
            character if !character.is_ascii() => {
                let mut buffer = [0u16; 2];

                for unit in character.encode_utf16(&mut buffer) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
            other => out.push(other),
        }
    }

    out
}

// ---------------------------------------------------------------- ViewEntry

/// The state shown by a component of the frontend's registry.
pub struct ViewEntry {
    pub(crate) entry: EntryBase,
    component: Option<String>,
    props: Option<Value>,
}

entry_methods!(ViewEntry);

impl ViewEntry {
    /// A new component (PHP's `make()`).
    pub fn make(name: impl Into<String>) -> Self {
        Self { entry: EntryBase::new(name), component: None, props: None }
    }

    /// The registry key of the component (`view()` in PHP).
    #[must_use]
    pub fn component(mut self, component: impl Into<String>) -> Self {
        self.component = Some(component.into());
        self
    }

    /// PHP's `props()`.
    #[must_use]
    pub fn props(mut self, props: Value) -> Self {
        self.props = Some(props);
        self
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        let state = self.entry.raw_state(scope, container);
        let props = vec![("component", json!(self.component)), ("props", self.props.clone().filter(|props| !crate::layout::is_empty(props)).unwrap_or(Value::Null))];
        let item = Item { state: &state, record: scope.record.as_ref(), related: None, scope };
        let url = json!(self.entry.url(&item));

        self.entry.render(&spec("ViewEntry", "view-entry"), scope, container, props, state.clone(), url)
    }
}
