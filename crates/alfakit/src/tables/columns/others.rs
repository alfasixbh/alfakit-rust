//! `IconColumn`, `ImageColumn` and `ColorColumn`.

use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::text::resolve_icon;
use super::{Column, ColumnBase, ColumnContext, put};
use crate::column_methods;
use crate::scope::Scope;
use crate::tables::support::{Cell, PerRow, is_blank, list_items, truthy, value_text};

// ---------------------------------------------------------------- IconColumn

/// An icon per record: the state as a boolean (check / cross), the state as an icon name, or
/// an icon chosen per state. A list state shows one icon per item.
#[derive(Clone)]
pub struct IconColumn {
    pub(crate) base: ColumnBase,
    boolean: bool,
    true_icon: Option<String>,
    false_icon: Option<String>,
    true_color: Option<String>,
    false_color: Option<String>,
    icon: Option<PerRow<Option<String>>>,
    color: Option<PerRow<Option<String>>>,
    size: Option<String>,
    wrap: bool,
}

column_methods!(IconColumn);

impl IconColumn {
    pub fn make(name: impl Into<String>) -> Self {
        Self { base: ColumnBase::new(name), boolean: false, true_icon: None, false_icon: None, true_color: None, false_color: None, icon: None, color: None, size: None, wrap: false }
    }

    /// `true` shows a check (`circle-check`, success), `false` a cross (`circle-x`, danger).
    #[must_use]
    pub fn boolean(mut self) -> Self {
        self.boolean = true;
        self
    }

    #[must_use]
    pub fn true_icon(mut self, icon: impl Into<String>) -> Self {
        self.true_icon = Some(icon.into());
        self
    }

    #[must_use]
    pub fn false_icon(mut self, icon: impl Into<String>) -> Self {
        self.false_icon = Some(icon.into());
        self
    }

    #[must_use]
    pub fn true_color(mut self, color: impl Into<String>) -> Self {
        self.true_color = Some(color.into());
        self
    }

    #[must_use]
    pub fn false_color(mut self, color: impl Into<String>) -> Self {
        self.false_color = Some(color.into());
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(PerRow::Fixed(Some(icon.into())));
        self
    }

    /// An icon per state (`cell.state` is the value, or one item of a list).
    #[must_use]
    pub fn icon_using(mut self, icon: impl Fn(&Cell) -> Option<String> + Send + Sync + 'static) -> Self {
        self.icon = Some(PerRow::Each(Arc::new(icon)));
        self
    }

    #[must_use]
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(PerRow::Fixed(Some(color.into())));
        self
    }

    #[must_use]
    pub fn color_using(mut self, color: impl Fn(&Cell) -> Option<String> + Send + Sync + 'static) -> Self {
        self.color = Some(PerRow::Each(Arc::new(color)));
        self
    }

    /// `xs`, `sm`, `md`, `lg`, `xl`, `2xl`.
    #[must_use]
    pub fn size(mut self, size: impl Into<String>) -> Self {
        self.size = Some(size.into());
        self
    }

    #[must_use]
    pub fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }

    fn icon_for(&self, cell: &Cell) -> (Option<String>, Option<String>) {
        if self.boolean {
            let on = truthy(cell.state);
            let icon = if on { self.true_icon.clone().unwrap_or_else(|| "circle-check".into()) } else { self.false_icon.clone().unwrap_or_else(|| "circle-x".into()) };
            let color = if on { self.true_color.clone().unwrap_or_else(|| "success".into()) } else { self.false_color.clone().unwrap_or_else(|| "danger".into()) };

            return (Some(resolve_icon(&icon)), Some(color));
        }

        let icon = self.icon.as_ref().and_then(|icon| icon.get(cell)).or_else(|| match cell.state {
            Value::String(text) => Some(text.clone()),
            _ => None,
        });

        (icon.map(|icon| resolve_icon(&icon)), self.color.as_ref().and_then(|color| color.get(cell)))
    }
}

impl Column for IconColumn {
    fn base(&self) -> &ColumnBase {
        &self.base
    }

    fn kind(&self) -> &str {
        "IconColumn"
    }

    fn schema_props(&self, _scope: &Scope, _context: &ColumnContext) -> Map<String, Value> {
        let mut object = Map::new();
        put(&mut object, "wrap", self.wrap.then_some(true));
        object
    }

    fn format(&self, cell: &Cell) -> Value {
        match cell.state {
            Value::Array(_) => Value::Array(list_items(cell.state).into_iter().filter(|item| !is_blank(item)).map(|item| if self.boolean { Value::Bool(truthy(&item)) } else { item }).collect()),
            state if self.boolean => Value::Bool(truthy(state)),
            state => state.clone(),
        }
    }

    fn cell_props(&self, cell: &Cell, _context: &ColumnContext) -> Map<String, Value> {
        let mut object = Map::new();

        if let Value::Array(_) = cell.state {
            let icons: Vec<Value> = list_items(cell.state)
                .into_iter()
                .filter(|item| !is_blank(item))
                .filter_map(|item| {
                    let (icon, color) = self.icon_for(&Cell { record: cell.record, state: &item, scope: cell.scope, row: cell.row });
                    let icon = icon?;
                    let mut entry = Map::new();
                    entry.insert("icon".into(), json!(icon));
                    entry.insert("color".into(), color.map_or(Value::Null, Value::String));
                    Some(Value::Object(entry))
                })
                .collect();

            object.insert("icons".into(), Value::Array(icons));
        } else {
            let (icon, color) = self.icon_for(cell);
            put(&mut object, "icon", icon);
            put(&mut object, "color", color);
        }

        put(&mut object, "size", self.size.clone());

        object
    }
}

// ---------------------------------------------------------------- ImageColumn

/// Images: a path (on the public disk) or URL, or a list of them.
#[derive(Clone)]
pub struct ImageColumn {
    pub(crate) base: ColumnBase,
    disk_url: String,
    circular: bool,
    square: bool,
    size: Option<Value>,
    height: Option<Value>,
    image_width: Option<Value>,
    stacked: bool,
    limit: Option<u64>,
    limited_remaining_text: bool,
    limited_remaining_text_size: Option<String>,
    wrap: bool,
    ring: Option<u64>,
    overlap: Option<u64>,
    default_image_url: Option<String>,
    alt: Option<PerRow<Option<String>>>,
    extra_img_attributes: Map<String, Value>,
}

column_methods!(ImageColumn);

impl ImageColumn {
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            base: ColumnBase::new(name),
            disk_url: "/storage".into(),
            circular: false,
            square: false,
            size: None,
            height: None,
            image_width: None,
            stacked: false,
            limit: None,
            limited_remaining_text: false,
            limited_remaining_text_size: None,
            wrap: false,
            ring: None,
            overlap: None,
            default_image_url: None,
            alt: None,
            extra_img_attributes: Map::new(),
        }
    }

    /// The URL relative paths are served under (the public disk's, `/storage` by default).
    #[must_use]
    pub fn disk_url(mut self, url: impl Into<String>) -> Self {
        self.disk_url = url.into().trim_end_matches('/').to_owned();
        self
    }

    #[must_use]
    pub fn circular(mut self) -> Self {
        self.circular = true;
        self
    }

    #[must_use]
    pub fn square(mut self) -> Self {
        self.square = true;
        self
    }

    /// Pixels (`40`) or a CSS length (`2rem`).
    #[must_use]
    pub fn size(mut self, size: impl Into<Value>) -> Self {
        self.size = Some(size.into());
        self
    }

    #[must_use]
    pub fn image_height(mut self, height: impl Into<Value>) -> Self {
        self.height = Some(height.into());
        self
    }

    #[must_use]
    pub fn image_width(mut self, width: impl Into<Value>) -> Self {
        self.image_width = Some(width.into());
        self
    }

    #[must_use]
    pub fn stacked(mut self) -> Self {
        self.stacked = true;
        self
    }

    /// At most this many images.
    #[must_use]
    pub fn limit(mut self, limit: u64) -> Self {
        self.limit = Some(limit);
        self
    }

    /// "+N" after the limited images, in a text size (`sm`).
    #[must_use]
    pub fn limited_remaining_text(mut self, size: Option<&str>) -> Self {
        self.limited_remaining_text = true;
        self.limited_remaining_text_size = size.map(str::to_owned);
        self
    }

    #[must_use]
    pub fn ring(mut self, width: u64) -> Self {
        self.ring = Some(width);
        self
    }

    #[must_use]
    pub fn overlap(mut self, overlap: u64) -> Self {
        self.overlap = Some(overlap);
        self
    }

    #[must_use]
    pub fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }

    /// Shown when the record has no image.
    #[must_use]
    pub fn default_image_url(mut self, url: impl Into<String>) -> Self {
        self.default_image_url = Some(url.into());
        self
    }

    #[must_use]
    pub fn alt_using(mut self, alt: impl Fn(&Cell) -> Option<String> + Send + Sync + 'static) -> Self {
        self.alt = Some(PerRow::Each(Arc::new(alt)));
        self
    }

    #[must_use]
    pub fn extra_img_attributes(mut self, attributes: Value) -> Self {
        if let Value::Object(attributes) = attributes {
            crate::html::merge_attributes(&mut self.extra_img_attributes, attributes);
        }
        self
    }

    fn url_of(&self, path: &str) -> String {
        if path.starts_with("http://") || path.starts_with("https://") || path.starts_with('/') || path.starts_with("data:image/") {
            path.to_owned()
        } else {
            format!("{}/{}", self.disk_url, path.trim_start_matches('/'))
        }
    }
}

impl Column for ImageColumn {
    fn base(&self) -> &ColumnBase {
        &self.base
    }

    fn kind(&self) -> &str {
        "ImageColumn"
    }

    fn schema_props(&self, _scope: &Scope, _context: &ColumnContext) -> Map<String, Value> {
        let mut object = Map::new();

        put(&mut object, "circular", self.circular.then_some(true));
        put(&mut object, "square", self.square.then_some(true));
        put(&mut object, "size", self.size.clone().unwrap_or_else(|| json!(40)));
        put(&mut object, "height", self.height.clone());
        put(&mut object, "imageWidth", self.image_width.clone());
        put(&mut object, "stacked", self.stacked.then_some(true));
        put(&mut object, "limit", self.limit);
        put(&mut object, "limitedRemainingText", self.limited_remaining_text.then_some(true));
        put(&mut object, "limitedRemainingTextSize", self.limited_remaining_text_size.clone());
        put(&mut object, "wrap", self.wrap.then_some(true));
        put(&mut object, "ring", self.ring);
        put(&mut object, "overlap", self.overlap);

        object
    }

    fn format(&self, cell: &Cell) -> Value {
        let mut urls: Vec<Value> = list_items(cell.state)
            .iter()
            .filter_map(|path| match path {
                Value::String(text) if !text.trim().is_empty() => Some(Value::String(self.url_of(text.trim()))),
                _ => None,
            })
            .collect();

        if urls.is_empty()
            && let Some(default) = &self.default_image_url
        {
            urls.push(Value::String(default.clone()));
        }

        Value::Array(urls)
    }

    fn cell_props(&self, cell: &Cell, _context: &ColumnContext) -> Map<String, Value> {
        let mut object = Map::new();

        put(&mut object, "alt", self.alt.as_ref().and_then(|alt| alt.get(cell)));
        put(&mut object, "extraImgAttributes", (!self.extra_img_attributes.is_empty()).then(|| Value::Object(self.extra_img_attributes.clone())));

        object
    }
}

// ---------------------------------------------------------------- ColorColumn

/// A colour swatch per record (CSS colours only: names, hex, `rgb()`, `hsl()`, `oklch()`).
#[derive(Clone)]
pub struct ColorColumn {
    pub(crate) base: ColumnBase,
    size: Option<String>,
    weight: Option<String>,
    font_family: Option<String>,
    line_clamp: Option<u32>,
    badge: bool,
    copyable: bool,
    copy_message: Option<String>,
    copy_message_duration: Option<u64>,
    wrap: bool,
}

column_methods!(ColorColumn);

impl ColorColumn {
    pub fn make(name: impl Into<String>) -> Self {
        Self { base: ColumnBase::new(name), size: None, weight: None, font_family: None, line_clamp: None, badge: false, copyable: false, copy_message: None, copy_message_duration: None, wrap: false }
    }

    #[must_use]
    pub fn size(mut self, size: impl Into<String>) -> Self {
        self.size = Some(size.into());
        self
    }

    #[must_use]
    pub fn weight(mut self, weight: impl Into<String>) -> Self {
        self.weight = Some(weight.into());
        self
    }

    #[must_use]
    pub fn font_family(mut self, family: impl Into<String>) -> Self {
        self.font_family = Some(family.into());
        self
    }

    #[must_use]
    pub fn line_clamp(mut self, lines: u32) -> Self {
        self.line_clamp = Some(lines);
        self
    }

    #[must_use]
    pub fn badge(mut self) -> Self {
        self.badge = true;
        self
    }

    #[must_use]
    pub fn copyable(mut self) -> Self {
        self.copyable = true;
        self
    }

    #[must_use]
    pub fn copy_message(mut self, message: impl Into<String>) -> Self {
        self.copy_message = Some(message.into());
        self
    }

    #[must_use]
    pub fn copy_message_duration(mut self, milliseconds: u64) -> Self {
        self.copy_message_duration = Some(milliseconds);
        self
    }

    #[must_use]
    pub fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }
}

/// A CSS colour when it is one the renderer may put in a `style`: a name, `#hex`, or a colour
/// function without anything that could close the declaration.
pub fn css_color(color: &str) -> Option<String> {
    let color = color.trim();

    if color.is_empty() || color.contains([';', '{', '}', '<', '>', '"', '\'', '\\']) || color.to_ascii_lowercase().contains("url(") || color.to_ascii_lowercase().contains("expression") {
        return None;
    }

    let lower = color.to_ascii_lowercase();
    let is_hex = lower.starts_with('#') && matches!(lower.len(), 4 | 5 | 7 | 9) && lower[1..].chars().all(|character| character.is_ascii_hexdigit());
    let is_function = ["rgb(", "rgba(", "hsl(", "hsla(", "hwb(", "lab(", "lch(", "oklab(", "oklch(", "color(", "var(--"].iter().any(|prefix| lower.starts_with(prefix)) && lower.ends_with(')');
    let is_name = lower.chars().all(|character| character.is_ascii_alphabetic());

    (is_hex || is_function || is_name).then(|| color.to_owned())
}

impl Column for ColorColumn {
    fn base(&self) -> &ColumnBase {
        &self.base
    }

    fn kind(&self) -> &str {
        "ColorColumn"
    }

    fn schema_props(&self, _scope: &Scope, _context: &ColumnContext) -> Map<String, Value> {
        let mut object = Map::new();

        put(&mut object, "size", self.size.clone());
        put(&mut object, "weight", self.weight.clone());
        put(&mut object, "fontFamily", self.font_family.clone());
        put(&mut object, "lineClamp", self.line_clamp);
        put(&mut object, "badge", self.badge.then_some(true));
        put(&mut object, "copyable", self.copyable.then_some(true));
        put(&mut object, "copyMessage", self.copy_message.clone());
        put(&mut object, "copyMessageDuration", self.copy_message_duration);
        put(&mut object, "wrap", self.wrap.then_some(true));

        object
    }

    fn format(&self, cell: &Cell) -> Value {
        match cell.state {
            Value::Null => Value::Null,
            Value::Array(_) => Value::Array(list_items(cell.state).iter().filter_map(|item| css_color(&value_text(item)).map(Value::String)).collect()),
            state => css_color(&value_text(state)).map_or(Value::Null, Value::String),
        }
    }
}
