//! `RichEditor` (HTML, edited with TipTap) and `MarkdownEditor` (Markdown, previewed as HTML
//! rendered on the server).
//!
//! Saved HTML is sanitised (`sanitize_html`): text formatting, headings, lists, quotes, code,
//! tables, links with the allowed protocols, images, and inline colours and alignment. Not
//! ported: custom blocks, mentions, editor plugins and moving pasted attachments into place.

use std::collections::{HashMap, HashSet};

use laravel::validation::Rule;
use serde_json::{Map, Value, json};

use super::base::{FieldBase, truthy};
use super::file_upload::{UploadPolicy, owner_of};
use super::translatable::Translatable;
use crate::component::Field;
use crate::record::Record;
use crate::scope::Scope;
use crate::validation::FieldRules;
use crate::{field_common, field_component, field_methods};

const RICH_TOOLBAR: &[&str] =
    &["bold", "italic", "underline", "strike", "link", "|", "h2", "h3", "blockquote", "codeBlock", "|", "bulletList", "orderedList", "|", "attachFiles", "undo", "redo"];
const MARKDOWN_TOOLBAR: &[&str] =
    &["bold", "italic", "strike", "link", "|", "heading", "blockquote", "codeBlock", "|", "bulletList", "orderedList", "table", "|", "attachFiles", "undo", "redo"];
const GRID_FLOATING_TOOLBAR: &[&str] = &["gridAddColumnBefore", "gridAddColumnAfter", "gridDeleteColumn", "gridDelete"];
const ATTACHMENT_TYPES: &[&str] = &["image/png", "image/jpeg", "image/gif", "image/webp"];

/// The default `textColor` palette: value and English label.
const TEXT_COLORS: &[(&str, &str)] = &[
    ("#dc2626", "Red"),
    ("#ea580c", "Orange"),
    ("#d97706", "Amber"),
    ("#16a34a", "Green"),
    ("#0d9488", "Teal"),
    ("#2563eb", "Blue"),
    ("#4f46e5", "Indigo"),
    ("#9333ea", "Purple"),
    ("#db2777", "Pink"),
    ("#4b5563", "Gray"),
];

/// A colour the sanitiser keeps: `#rgb`, `#rrggbb`, `rgb()`, `hsl()` or a name.
fn is_safe_color(color: &str) -> bool {
    let color = color.trim();

    if let Some(hex) = color.strip_prefix('#') {
        return matches!(hex.len(), 3 | 4 | 6 | 8) && hex.chars().all(|c| c.is_ascii_hexdigit());
    }

    if let Some(inner) = color.strip_prefix("rgb(").or_else(|| color.strip_prefix("rgba(")).or_else(|| color.strip_prefix("hsl(")).or_else(|| color.strip_prefix("hsla(")) {
        return inner.strip_suffix(')').is_some_and(|inner| inner.chars().all(|c| c.is_ascii_digit() || " ,.%/deg".contains(c)));
    }

    !color.is_empty() && color.chars().all(|c| c.is_ascii_alphabetic())
}

/// A toolbar entry: a button, a separated group of buttons, or a dropdown group.
#[derive(Clone, Debug)]
pub enum ToolbarItem {
    Button(String),
    /// Buttons with a separator before and after (`[['bold', 'italic'], ['h2']]`).
    Section(Vec<ToolbarItem>),
    /// A dropdown of buttons (`ToolbarButtonGroup`).
    Group(ToolbarButtonGroup),
}

impl From<&str> for ToolbarItem {
    fn from(button: &str) -> Self {
        Self::Button(button.to_owned())
    }
}

impl From<String> for ToolbarItem {
    fn from(button: String) -> Self {
        Self::Button(button)
    }
}

impl From<ToolbarButtonGroup> for ToolbarItem {
    fn from(group: ToolbarButtonGroup) -> Self {
        Self::Group(group)
    }
}

impl<T: Into<ToolbarItem>> From<Vec<T>> for ToolbarItem {
    fn from(items: Vec<T>) -> Self {
        Self::Section(items.into_iter().map(Into::into).collect())
    }
}

/// A dropdown of toolbar buttons.
#[derive(Clone, Debug, Default)]
pub struct ToolbarButtonGroup {
    label: String,
    icon: Option<String>,
    buttons: Vec<String>,
    textual: bool,
}

impl ToolbarButtonGroup {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(label: impl Into<String>, buttons: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self { label: label.into(), icon: None, buttons: buttons.into_iter().map(Into::into).collect(), textual: false }
    }

    /// Sets `icon` (icon).
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// The buttons show their names instead of icons.
    #[must_use]
    pub fn textual_buttons(mut self) -> Self {
        self.textual = true;
        self
    }
}

fn serialize_toolbar(items: &[ToolbarItem], disabled: &[String], groups: &mut Vec<(String, Value)>) -> Vec<String> {
    let mut serialized: Vec<String> = Vec::new();

    for item in items {
        match item {
            ToolbarItem::Section(nested) => {
                let nested = serialize_toolbar(nested, disabled, groups);

                if !nested.is_empty() && !serialized.is_empty() && serialized.last().map(String::as_str) != Some("|") {
                    serialized.push("|".into());
                }

                serialized.extend(nested);
            }
            ToolbarItem::Group(group) => {
                let names: Vec<&String> = group.buttons.iter().filter(|name| !disabled.contains(name)).collect();

                if names.is_empty() {
                    continue;
                }

                let key = format!("group:{}", groups.len());
                let mut schema = Map::new();
                schema.insert("label".into(), json!(group.label));
                if let Some(icon) = &group.icon {
                    schema.insert("icon".into(), json!(crate::icons::resolve(icon)));
                }
                schema.insert("buttons".into(), json!(names));
                if group.textual {
                    schema.insert("textual".into(), json!(true));
                }
                groups.push((key.clone(), Value::Object(schema)));
                serialized.push(key);
            }
            ToolbarItem::Button(button) => {
                if button == "|" || !disabled.contains(button) {
                    serialized.push(button.clone());
                }
            }
        }
    }

    serialized
}

fn flatten(items: &[ToolbarItem]) -> Vec<String> {
    items
        .iter()
        .flat_map(|item| match item {
            ToolbarItem::Button(button) => vec![button.clone()],
            ToolbarItem::Section(nested) => flatten(nested),
            ToolbarItem::Group(group) => group.buttons.clone(),
        })
        .collect()
}

/// The options both editors share.
#[derive(Clone)]
struct EditorOptions {
    toolbar: Vec<ToolbarItem>,
    disabled: Vec<String>,
    floating: Vec<(String, Vec<ToolbarItem>)>,
    disk: String,
    directory: Option<String>,
    accepted_file_types: Vec<String>,
    max_size: u64,
    text_colors: Option<Vec<(String, String)>>,
    custom_text_colors: bool,
    link_protocols: Option<Vec<String>>,
    min_height: Option<u32>,
    max_height: Option<u32>,
    sticky_toolbar: bool,
    sticky_panels: bool,
    sticky_offset: Option<String>,
    resizable_images: bool,
    minimal_custom_block_controls: bool,
    custom_blocks_grid: bool,
    searchable_custom_blocks: bool,
    active_panel: Option<String>,
    merge_tags: Vec<(String, String)>,
    translatable: Option<Translatable>,
}

impl EditorOptions {
    fn new(toolbar: &[&str]) -> Self {
        Self {
            toolbar: toolbar.iter().map(|button| ToolbarItem::from(*button)).collect(),
            disabled: Vec::new(),
            floating: Vec::new(),
            disk: "public".into(),
            directory: None,
            accepted_file_types: ATTACHMENT_TYPES.iter().map(|kind| (*kind).to_owned()).collect(),
            max_size: super::file_upload::DEFAULT_MAX_KB,
            text_colors: None,
            custom_text_colors: false,
            link_protocols: None,
            min_height: None,
            max_height: None,
            sticky_toolbar: false,
            sticky_panels: false,
            sticky_offset: None,
            resizable_images: false,
            minimal_custom_block_controls: false,
            custom_blocks_grid: false,
            searchable_custom_blocks: false,
            active_panel: None,
            merge_tags: Vec::new(),
            translatable: None,
        }
    }

    fn props(&self, scope: &Scope) -> Map<String, Value> {
        let mut groups = Vec::new();
        let mut toolbar = self.toolbar.clone();

        if !self.merge_tags.is_empty() && !toolbar.is_empty() && !flatten(&toolbar).iter().any(|button| button == "mergeTags") {
            toolbar.push("|".into());
            toolbar.push("mergeTags".into());
        }

        let buttons = serialize_toolbar(&toolbar, &self.disabled, &mut groups);
        let mut floating: Map<String, Value> = Map::new();

        for (node, items) in &self.floating {
            let serialized = serialize_toolbar(items, &self.disabled, &mut groups);
            if !serialized.is_empty() {
                floating.insert(node.clone(), json!(serialized));
            }
        }

        let group_buttons: Vec<String> = groups.iter().flat_map(|(_, group)| group["buttons"].as_array().cloned().unwrap_or_default()).filter_map(|b| b.as_str().map(str::to_owned)).collect();

        if (buttons.iter().any(|button| button == "grid") || group_buttons.iter().any(|button| button == "grid")) && !floating.contains_key("grid") {
            let grid: Vec<&str> = GRID_FLOATING_TOOLBAR.iter().copied().filter(|button| !self.disabled.iter().any(|disabled| disabled == button)).collect();
            if !grid.is_empty() {
                floating.insert("grid".into(), json!(grid));
            }
        }

        let all: HashSet<String> = buttons
            .iter()
            .cloned()
            .chain(floating.values().flat_map(|list| list.as_array().cloned().unwrap_or_default()).filter_map(|b| b.as_str().map(str::to_owned)))
            .chain(group_buttons)
            .collect();
        let has_text_color = all.contains("textColor");
        let colors: Vec<Value> = match &self.text_colors {
            Some(colors) => colors.iter().filter(|(value, _)| is_safe_color(value)).map(|(value, label)| json!({ "value": value, "label": label })).collect(),
            None => TEXT_COLORS.iter().map(|(value, label)| json!({ "value": value, "label": label })).collect(),
        };
        let policy = UploadPolicy::token(Some(self.max_size), Some(self.accepted_file_types.clone()), owner_of(&scope.user.key));

        let mut props = Map::new();
        props.insert("toolbarButtons".into(), json!(buttons));
        props.insert("toolbarButtonGroups".into(), if groups.is_empty() { Value::Null } else { Value::Object(groups.into_iter().collect()) });
        props.insert("floatingToolbars".into(), if floating.is_empty() { Value::Null } else { Value::Object(floating) });
        props.insert(
            "fileAttachments".into(),
            json!({
                "disk": self.disk,
                "directory": self.directory,
                "acceptedFileTypes": self.accepted_file_types,
                "maxSize": self.max_size,
                "uploadPolicy": policy,
            }),
        );
        if policy.is_none() {
            if let Some(attachments) = props.get_mut("fileAttachments").and_then(Value::as_object_mut) {
                attachments.remove("uploadPolicy");
            }
        }
        props.insert("textColors".into(), if has_text_color { json!(colors) } else { Value::Null });
        props.insert("customTextColors".into(), truthy(has_text_color && self.custom_text_colors));
        props.insert("linkProtocols".into(), json!(self.link_protocols));
        props.insert("minHeight".into(), json!(self.min_height));
        props.insert("maxHeight".into(), json!(self.max_height));
        props.insert("stickyToolbar".into(), truthy(self.sticky_toolbar));
        props.insert("stickyPanels".into(), truthy(self.sticky_panels));
        props.insert(
            "stickyOffset".into(),
            if self.sticky_toolbar || self.sticky_panels { json!(self.sticky_offset) } else { Value::Null },
        );
        props.insert("resizableImages".into(), truthy(self.resizable_images));
        props.insert("minimalCustomBlockControls".into(), truthy(self.minimal_custom_block_controls));
        props.insert("customBlocksGrid".into(), truthy(self.custom_blocks_grid));
        props.insert("searchableCustomBlocks".into(), truthy(self.searchable_custom_blocks));
        props.insert("activePanel".into(), json!(self.active_panel));
        props.insert(
            "mergeTags".into(),
            if self.merge_tags.is_empty() { Value::Null } else { json!(self.merge_tags.iter().map(|(id, label)| json!({ "id": id, "label": label })).collect::<Vec<_>>()) },
        );

        props
    }

    fn translatable_schema(&self, schema: &mut Value, required: bool) {
        if let Some(translatable) = &self.translatable {
            schema["translatable"] = translatable.schema(required);
            if let Value::Object(object) = schema {
                object.remove("required");
            }
        }
    }
}

/// The editor builder methods, on a struct with `editor: EditorOptions`.
macro_rules! editor_methods {
    ($type:ty) => {
        impl $type {
            /// The toolbar: buttons, `"|"` separators, sections (`vec![...]`) and
            /// `ToolbarButtonGroup`s: `toolbar_buttons(vec![vec!["bold", "italic"], vec!["h2"]])`.
            #[must_use]
            pub fn toolbar_buttons<T: Into<ToolbarItem>>(mut self, items: Vec<T>) -> Self {
                self.editor.toolbar = items.into_iter().map(Into::into).collect();
                self
            }

            /// Sets `disable_toolbar_buttons` (disable toolbar buttons).
            #[must_use]
            pub fn disable_toolbar_buttons(mut self, buttons: impl IntoIterator<Item = impl Into<String>>) -> Self {
                self.editor.disabled.extend(buttons.into_iter().map(Into::into));
                self
            }

            /// Sets `disable_all_toolbar_buttons` (disable all toolbar buttons).
            #[must_use]
            pub fn disable_all_toolbar_buttons(mut self) -> Self {
                self.editor.toolbar.clear();
                self
            }

            /// A toolbar shown over a kind of node (`"paragraph"`, `"table"`, `"grid"`).
            #[must_use]
            pub fn floating_toolbar<T: Into<ToolbarItem>>(mut self, node: impl Into<String>, items: Vec<T>) -> Self {
                self.editor.floating.push((node.into(), items.into_iter().map(Into::into).collect()));
                self
            }

            /// Sets `file_attachments_disk` (file attachments disk).
            #[must_use]
            pub fn file_attachments_disk(mut self, disk: impl Into<String>) -> Self {
                self.editor.disk = disk.into();
                self
            }

            /// Sets `file_attachments_directory` (file attachments directory).
            #[must_use]
            pub fn file_attachments_directory(mut self, directory: impl Into<String>) -> Self {
                self.editor.directory = Some(directory.into());
                self
            }

            /// Sets `file_attachments_accepted_file_types` (file attachments accepted file types).
            #[must_use]
            pub fn file_attachments_accepted_file_types(mut self, types: impl IntoIterator<Item = impl Into<String>>) -> Self {
                self.editor.accepted_file_types = types.into_iter().map(Into::into).collect();
                self
            }

            /// In kilobytes.
            #[must_use]
            pub fn file_attachments_max_size(mut self, kilobytes: u64) -> Self {
                self.editor.max_size = kilobytes;
                self
            }

            /// The `textColor` palette: `[("#ff6600", "Brand")]`.
            #[must_use]
            pub fn text_colors(mut self, colors: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>) -> Self {
                self.editor.text_colors = Some(colors.into_iter().map(|(value, label)| (value.into(), label.into())).collect());
                self
            }

            /// Any colour, not only the palette.
            #[must_use]
            pub fn custom_text_colors(mut self) -> Self {
                self.editor.custom_text_colors = true;
                self
            }

            /// The link protocols allowed (default `http`, `https`, `mailto`, `tel`).
            #[must_use]
            pub fn link_protocols(mut self, protocols: impl IntoIterator<Item = impl Into<String>>) -> Self {
                self.editor.link_protocols = Some(protocols.into_iter().map(|protocol| protocol.into().trim_end_matches(':').to_lowercase()).collect());
                self
            }

            /// In pixels.
            #[must_use]
            pub fn min_height(mut self, pixels: u32) -> Self {
                self.editor.min_height = Some(pixels);
                self
            }

            /// In pixels.
            #[must_use]
            pub fn max_height(mut self, pixels: u32) -> Self {
                self.editor.max_height = Some(pixels);
                self
            }

            /// Sets `sticky_toolbar` (sticky toolbar).
            #[must_use]
            pub fn sticky_toolbar(mut self) -> Self {
                self.editor.sticky_toolbar = true;
                self
            }

            /// Sets `sticky_panels` (sticky panels).
            #[must_use]
            pub fn sticky_panels(mut self) -> Self {
                self.editor.sticky_panels = true;
                self
            }

            /// A CSS length (`"4rem"`) the sticky parts keep from the top.
            #[must_use]
            pub fn sticky_offset(mut self, offset: impl Into<String>) -> Self {
                self.editor.sticky_offset = Some(offset.into());
                self
            }

            /// Sets `resizable_images` (resizable images).
            #[must_use]
            pub fn resizable_images(mut self) -> Self {
                self.editor.resizable_images = true;
                self
            }

            /// Sets `minimal_custom_block_controls` (minimal custom block controls).
            #[must_use]
            pub fn minimal_custom_block_controls(mut self) -> Self {
                self.editor.minimal_custom_block_controls = true;
                self
            }

            /// Sets `custom_blocks_grid` (custom blocks grid).
            #[must_use]
            pub fn custom_blocks_grid(mut self) -> Self {
                self.editor.custom_blocks_grid = true;
                self
            }

            /// Sets `searchable_custom_blocks` (searchable custom blocks).
            #[must_use]
            pub fn searchable_custom_blocks(mut self) -> Self {
                self.editor.searchable_custom_blocks = true;
                self
            }

            /// The side panel open at first (`"mergeTags"`).
            #[must_use]
            pub fn active_panel(mut self, panel: impl Into<String>) -> Self {
                self.editor.active_panel = Some(panel.into());
                self
            }

            /// Placeholders users insert (`{{ name }}`), with labels from their names.
            #[must_use]
            pub fn merge_tags(mut self, tags: impl IntoIterator<Item = impl Into<String>>) -> Self {
                self.editor.merge_tags = tags.into_iter().map(Into::into).map(|tag: String| (tag.clone(), super::base::label_from_name(&tag))).collect();
                self
            }

            /// Labels of merge tags: `[("name", "Full name")]`.
            #[must_use]
            pub fn merge_tag_labels(mut self, labels: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>) -> Self {
                let labels: HashMap<String, String> = labels.into_iter().map(|(tag, label)| (tag.into(), label.into())).collect();
                for (tag, label) in &mut self.editor.merge_tags {
                    if let Some(custom) = labels.get(tag) {
                        *label = custom.clone();
                    }
                }
                self
            }

            /// One value per language (`["en", "ar"]`), stored as JSON.
            #[must_use]
            pub fn translatable(mut self, locales: impl IntoIterator<Item = impl Into<String>>) -> Self {
                self.editor.translatable = Some(Translatable { locales: locales.into_iter().map(Into::into).collect(), required_locales: None });
                self
            }
        }
    };
}

/// HTML as the rich editor may save it: TipTap's formatting, links with `protocols` (default
/// `http`, `https`, `mailto`, `tel`), images, and inline colours and alignment.
pub fn sanitize_html(html: &str, protocols: Option<&[String]>) -> String {
    let protocols: HashSet<&str> = match protocols {
        Some(protocols) => protocols.iter().map(String::as_str).collect(),
        None => ["http", "https", "mailto", "tel"].into_iter().collect(),
    };
    let tags: HashSet<&str> = [
        "p", "br", "strong", "b", "em", "i", "u", "s", "strike", "del", "a", "h1", "h2", "h3", "h4", "h5", "h6", "blockquote", "pre", "code", "ul", "ol", "li", "hr",
        "img", "span", "mark", "sub", "sup", "table", "thead", "tbody", "tfoot", "tr", "th", "td", "colgroup", "col", "div", "details", "summary", "figure", "figcaption",
    ]
    .into_iter()
    .collect();
    let mut attributes: HashMap<&str, HashSet<&str>> = HashMap::new();
    attributes.insert("a", ["href", "target"].into_iter().collect());
    attributes.insert("img", ["src", "alt", "title", "width", "height"].into_iter().collect());
    attributes.insert("th", ["colspan", "rowspan", "colwidth"].into_iter().collect());
    attributes.insert("td", ["colspan", "rowspan", "colwidth"].into_iter().collect());
    attributes.insert("ol", ["start", "type"].into_iter().collect());
    attributes.insert("details", ["open"].into_iter().collect());

    let mut schemes: HashSet<&str> = protocols;
    schemes.insert("data");

    ammonia::Builder::default()
        .tags(tags)
        .tag_attributes(attributes)
        .generic_attributes(["style", "class"].into_iter().collect())
        .generic_attribute_prefixes(["data-"].into_iter().collect())
        .url_schemes(schemes)
        .link_rel(Some("noopener noreferrer nofollow"))
        .attribute_filter(|element, attribute, value| match (element, attribute) {
            (_, "style") => {
                let kept: Vec<String> = value
                    .split(';')
                    .filter_map(|declaration| {
                        let (property, value) = declaration.split_once(':')?;
                        let property = property.trim().to_lowercase();
                        let value = value.trim();
                        let safe = match property.as_str() {
                            "color" | "background-color" => is_safe_color(value),
                            "text-align" => matches!(value, "left" | "right" | "center" | "justify" | "start" | "end"),
                            _ => false,
                        };
                        safe.then(|| format!("{property}: {value}"))
                    })
                    .collect();
                (!kept.is_empty()).then(|| kept.join("; ").into())
            }
            ("img", "src") if value.starts_with("data:") && !value.starts_with("data:image/") => None,
            ("a", "href") if value.starts_with("data:") => None,
            ("img", "width" | "height") if !value.chars().all(|c| c.is_ascii_digit()) => None,
            _ => Some(value.into()),
        })
        .clean(html)
        .to_string()
}

/// Markdown as HTML: CommonMark with tables and strikethrough, raw HTML escaped, sanitised.
pub fn markdown_to_html(markdown: &str) -> String {
    use pulldown_cmark::{Event, Options, Parser};

    let parser = Parser::new_ext(markdown, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH).map(|event| match event {
        Event::Html(html) | Event::InlineHtml(html) => Event::Text(html),
        other => other,
    });
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, parser);

    sanitize_html(&html, None)
}

fn text_rules(base: &FieldBase, scope: &Scope, translatable: &Option<Translatable>) -> FieldRules {
    let rules = base.rules_with(scope, |rules| {
        rules.add("string", Rule::string());
    });

    match translatable {
        Some(translatable) => translatable.rules(rules),
        None => rules,
    }
}

fn hydrate_text(base: &FieldBase, record: &Record, translatable: &Option<Translatable>) -> Value {
    let value = record.get(base.path());

    base.format(match translatable {
        Some(translatable) => translatable.hydrate(value),
        None => value.cloned().unwrap_or(Value::Null),
    })
}

// ---------------------------------------------------------------- RichEditor

/// A WYSIWYG editor; the state is HTML.
#[derive(Clone)]
pub struct RichEditor {
    pub(crate) base: FieldBase,
    editor: EditorOptions,
}

field_methods!(RichEditor);
field_component!(RichEditor);
editor_methods!(RichEditor);

impl RichEditor {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self { base: FieldBase::new(name), editor: EditorOptions::new(RICH_TOOLBAR) }
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let mut schema = self.base.to_schema("RichEditor", scope, self.editor.props(scope));
        self.editor.translatable_schema(&mut schema, self.base.required.get(scope));
        schema
    }

    fn clean(&self, value: Value) -> Value {
        match value {
            Value::String(html) if html.trim().is_empty() => Value::Null,
            Value::String(html) => json!(sanitize_html(&html, self.editor.link_protocols.as_deref())),
            other => other,
        }
    }
}

impl Field for RichEditor {
    field_common!();

    fn default_state(&self, _scope: &Scope) -> Value {
        match &self.editor.translatable {
            Some(translatable) => translatable.hydrate(self.base.default.as_ref()),
            None => self.base.default_or(Value::Null),
        }
    }

    fn hydrate(&self, record: &Record) -> Value {
        hydrate_text(&self.base, record, &self.editor.translatable)
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        let value = match &self.editor.translatable {
            Some(translatable) => translatable.dehydrate(value, |value| self.clean(value)),
            None => self.clean(value),
        };

        self.base.finish(value)
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        text_rules(&self.base, scope, &self.editor.translatable)
    }
}

// ---------------------------------------------------------------- MarkdownEditor

/// A Markdown editor; the state is Markdown, the preview HTML is rendered on the server.
#[derive(Clone)]
pub struct MarkdownEditor {
    pub(crate) base: FieldBase,
    editor: EditorOptions,
}

field_methods!(MarkdownEditor);
field_component!(MarkdownEditor);
editor_methods!(MarkdownEditor);

impl MarkdownEditor {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self { base: FieldBase::new(name), editor: EditorOptions::new(MARKDOWN_TOOLBAR) }
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let render = |value: &Value| match value {
            Value::String(markdown) if !markdown.trim().is_empty() => json!(markdown_to_html(markdown)),
            _ => Value::Null,
        };
        let state = scope.get(self.base.path()).cloned().unwrap_or(Value::Null);
        let html = match (&self.editor.translatable, &state) {
            (Some(_), Value::Object(map)) if !map.is_empty() => Value::Object(map.iter().map(|(code, value)| (code.clone(), render(value))).collect()),
            (Some(_), _) => Value::Null,
            (None, value) => render(value),
        };
        let mut props = self.editor.props(scope);
        props.insert("html".into(), html);

        let mut schema = self.base.to_schema("MarkdownEditor", scope, props);
        self.editor.translatable_schema(&mut schema, self.base.required.get(scope));
        schema
    }
}

impl Field for MarkdownEditor {
    field_common!();

    fn default_state(&self, _scope: &Scope) -> Value {
        match &self.editor.translatable {
            Some(translatable) => translatable.hydrate(self.base.default.as_ref()),
            None => self.base.default_or(Value::Null),
        }
    }

    fn hydrate(&self, record: &Record) -> Value {
        hydrate_text(&self.base, record, &self.editor.translatable)
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        let clean = |value: Value| match value {
            Value::String(text) if text.is_empty() => Value::Null,
            other => other,
        };
        let value = match &self.editor.translatable {
            Some(translatable) => translatable.dehydrate(value, clean),
            None => clean(value),
        };

        self.base.finish(value)
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        text_rules(&self.base, scope, &self.editor.translatable)
    }
}
