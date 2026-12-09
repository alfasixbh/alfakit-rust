//! Table columns. Each column knows its header schema (`ColumnSchema`) and how to render a
//! record's cell. What every column shares lives in [`ColumnBase`]; the builder methods for it
//! come from [`column_methods!`](crate::column_methods).

mod editable;
mod others;
mod text;

pub use editable::{CheckboxColumn, ColumnOption, Editable, SelectColumn, StateCast, TextInputColumn, ToggleColumn};
pub use others::{ColorColumn, IconColumn, ImageColumn};
pub use text::TextColumn;

use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::summarizers::Summarizer;
use super::support::{Cell, PerRow, RowFn, RowLoop, label_from_name, safe_url};
use crate::record::Record;
use crate::scope::Scope;

/// Per-request context of a table's columns: options loaded before rendering
/// (relationship options of a `SelectColumn`).
#[derive(Clone, Default)]
pub struct ColumnContext {
    /// `relation → (value, label)` options loaded from the data source.
    pub relation_options: std::collections::HashMap<String, Vec<(Value, String)>>,
    /// The request's language, for default labels.
    pub translator: crate::i18n::Translator,
}

impl ColumnContext {
    /// A translation key's line, or the text itself when it is not a key.
    pub fn t(&self, key: &str) -> String {
        self.translator.t(key, &[])
    }
}

/// A table column.
pub trait Column: Send + Sync + 'static {
    /// What every column shares.
    fn base(&self) -> &ColumnBase;

    /// The `type` the renderer maps to a cell component (`TextColumn`).
    fn kind(&self) -> &str;

    /// Type-specific header keys, after the shared ones.
    fn schema_props(&self, scope: &Scope, context: &ColumnContext) -> Map<String, Value> {
        let _ = (scope, context);
        Map::new()
    }

    /// The state the cell shows (`state`), from the raw state.
    fn format(&self, cell: &Cell) -> Value {
        cell.state.clone()
    }

    /// Type-specific cell keys, after the shared ones.
    fn cell_props(&self, cell: &Cell, context: &ColumnContext) -> Map<String, Value> {
        let _ = (cell, context);
        Map::new()
    }

    /// The column's inline editing (toggle, checkbox, text input, select columns).
    fn editable(&self) -> Option<&Editable> {
        None
    }

    /// Relationships whose options must be loaded before rendering.
    fn relations_to_preload(&self) -> Vec<String> {
        Vec::new()
    }

    /// Checks a new value for the cell endpoint: `Err(message)` refuses it.
    fn validate_choice(&self, state: &Value, context: &ColumnContext) -> Result<(), String> {
        let _ = (state, context);
        Ok(())
    }

    // ------------------------------------------------------------ provided

    fn name(&self) -> &str {
        &self.base().name
    }

    fn is_sortable(&self) -> bool {
        self.base().sortable
    }

    fn is_searchable(&self) -> bool {
        self.base().searchable
    }

    /// Searched by the table's search box.
    fn is_globally_searchable(&self) -> bool {
        self.base().searchable && self.base().global_search
    }

    /// Searched by its own search field (`columnSearch[name]`).
    fn is_individually_searchable(&self) -> bool {
        self.base().searchable && self.base().individual_search
    }

    fn is_hidden(&self, scope: &Scope) -> bool {
        self.base().hidden.as_ref().is_some_and(|hidden| hidden(scope))
    }

    /// The raw state of a record's cell: `get_state_using`, the attribute (dotted for a
    /// relationship or a JSON column), then the default when blank.
    fn state(&self, record: &Record, scope: &Scope, row: RowLoop) -> Value {
        let base = self.base();
        let state = match &base.get_state_using {
            Some(callback) => callback(&Cell { record, state: &Value::Null, scope, row }),
            None => record_state(record, &base.name),
        };

        if super::support::is_blank(&state)
            && let Some(default) = &base.default
        {
            return default.clone();
        }

        state
    }

    /// The column in the header (`ColumnSchema`).
    fn schema(&self, scope: &Scope, context: &ColumnContext) -> Value {
        let base = self.base();
        let mut object = Map::new();

        object.insert("type".into(), json!(self.kind()));
        object.insert("name".into(), json!(base.name));
        object.insert("label".into(), json!(base.label()));
        put(&mut object, "sortable", self.is_sortable().then_some(true));
        put(&mut object, "searchable", self.is_individually_searchable().then_some(true));
        put(&mut object, "toggleable", base.toggleable.then_some(true));
        put(&mut object, "toggledHiddenByDefault", (base.toggleable && base.toggled_hidden_by_default).then_some(true));
        put(&mut object, "alignment", base.alignment.clone());
        put(&mut object, "verticalAlignment", base.vertical_alignment.clone());
        put(&mut object, "headerTooltip", base.header_tooltip.clone());
        put(&mut object, "width", base.width.clone());
        put(&mut object, "grow", (!base.grow).then_some(false));
        put(&mut object, "wrapHeader", base.wrap_header.then_some(true));
        put(&mut object, "visibleFrom", breakpoint(base.visible_from.as_deref()));
        put(&mut object, "hiddenFrom", breakpoint(base.hidden_from.as_deref()));
        put(&mut object, "extraHeaderAttributes", (!base.extra_header_attributes.is_empty()).then(|| Value::Object(base.extra_header_attributes.clone())));

        for (key, value) in self.schema_props(scope, context) {
            put(&mut object, &key, value);
        }

        Value::Object(object)
    }

    /// A record's cell.
    fn cell(&self, record: &Record, scope: &Scope, row: RowLoop, context: &ColumnContext) -> Value {
        let base = self.base();
        let state = self.state(record, scope, row);
        let cell = Cell { record, state: &state, scope, row };
        let disabled_click = base.disabled_click.as_ref().is_some_and(|disabled| disabled.get(&cell));
        let mut object = Map::new();

        put(&mut object, "state", self.format(&cell));

        if !disabled_click {
            let url = base.url.as_ref().and_then(|url| url.get(&cell)).and_then(|url| safe_url(&url));
            put(&mut object, "url", url);
            put(&mut object, "openUrlInNewTab", base.open_url_in_new_tab.then_some(true));
            put(&mut object, "action", base.action.clone());
        }

        put(&mut object, "disabledClick", disabled_click.then_some(true));
        put(&mut object, "tooltip", base.tooltip.as_ref().and_then(|tooltip| tooltip.get(&cell)));

        let mut attributes = Map::new();
        for stack in &base.extra_cell_attributes {
            crate::html::merge_attributes(&mut attributes, stack.get(&cell));
        }
        put(&mut object, "extraAttributes", (!attributes.is_empty()).then_some(Value::Object(attributes)));

        for (key, value) in self.cell_props(&cell, context) {
            put(&mut object, &key, value);
        }

        Value::Object(object)
    }

    /// The relationships the column reads (`author` for `author.name`), to load with the page.
    fn relationships(&self) -> Vec<String> {
        let base = self.base();

        std::iter::once(&base.name).chain(base.sort_columns.iter()).chain(base.search_columns.iter()).filter_map(|path| path.rsplit_once('.').map(|(relation, _)| relation.to_owned())).collect()
    }
}

/// Inserts `value` unless it is `null` (PHP's `Serializable::compact`).
pub(crate) fn put(object: &mut Map<String, Value>, key: &str, value: impl Into<Value>) {
    let value = value.into();

    if !value.is_null() {
        object.insert(key.to_owned(), value);
    }
}

/// A record's value at a path: `title`, `author.name` (a loaded relationship) or `meta.color`
/// (inside a JSON column, decoded when it is still text).
pub fn record_state(record: &Record, path: &str) -> Value {
    if let Some(value) = record.get(path) {
        return value.clone();
    }

    let mut parts = path.split('.');
    let Some(first) = parts.next() else { return Value::Null };
    let mut current = match record.attributes.get(first) {
        Some(Value::String(text)) => serde_json::from_str::<Value>(text).unwrap_or(Value::Null),
        Some(other) => other.clone(),
        None => return Value::Null,
    };

    for part in parts {
        current = pluck(current, part);
    }

    current
}

/// One step of a path: an object's attribute, a list's item by index, or the attribute of
/// every item of a list (`tags.name` of a has-many or belongs-to-many relationship).
fn pluck(current: Value, part: &str) -> Value {
    match current {
        Value::Object(mut map) => map.remove(part).unwrap_or(Value::Null),
        Value::Array(mut items) => match part.parse::<usize>() {
            Ok(index) => {
                if index < items.len() {
                    items.swap_remove(index)
                } else {
                    Value::Null
                }
            }
            Err(_) => Value::Array(items.into_iter().map(|item| pluck(item, part)).filter(|value| !value.is_null()).collect()),
        },
        _ => Value::Null,
    }
}

fn breakpoint(breakpoint: Option<&str>) -> Option<String> {
    breakpoint.filter(|breakpoint| matches!(*breakpoint, "sm" | "md" | "lg" | "xl" | "2xl")).map(str::to_owned)
}

type ScopeCondition = Arc<dyn Fn(&Scope) -> bool + Send + Sync>;

/// What every column shares.
#[derive(Clone, Default)]
pub struct ColumnBase {
    pub name: String,
    pub label: Option<String>,
    pub hidden: Option<ScopeCondition>,
    pub sortable: bool,
    /// The columns a sort orders by (`sortable(["status", "title"])`); the column's own
    /// name when empty.
    pub sort_columns: Vec<String>,
    pub searchable: bool,
    /// The columns a search looks in; the column's own name when empty.
    pub search_columns: Vec<String>,
    pub global_search: bool,
    pub individual_search: bool,
    pub split_individual_search: Option<bool>,
    pub toggleable: bool,
    pub toggled_hidden_by_default: bool,
    pub alignment: Option<String>,
    pub vertical_alignment: Option<String>,
    pub width: Option<String>,
    pub grow: bool,
    pub wrap_header: bool,
    pub visible_from: Option<String>,
    pub hidden_from: Option<String>,
    pub header_tooltip: Option<String>,
    pub extra_header_attributes: Map<String, Value>,
    pub extra_cell_attributes: Vec<PerRow<Map<String, Value>>>,
    pub url: Option<PerRow<Option<String>>>,
    pub open_url_in_new_tab: bool,
    pub action: Option<String>,
    pub tooltip: Option<PerRow<Option<String>>>,
    pub disabled_click: Option<PerRow<bool>>,
    pub get_state_using: Option<RowFn<Value>>,
    pub default: Option<Value>,
    pub summarizers: Vec<Summarizer>,
}

impl ColumnBase {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), global_search: true, grow: true, ..Self::default() }
    }

    /// The label, or one made from the name (`author.name` → `Author`).
    pub fn label(&self) -> String {
        self.label.clone().unwrap_or_else(|| label_from_name(&self.name))
    }

    /// The columns a sort orders by.
    pub fn sort_columns(&self) -> Vec<String> {
        if self.sort_columns.is_empty() { vec![self.name.clone()] } else { self.sort_columns.clone() }
    }

    /// The columns a search looks in.
    pub fn search_columns(&self) -> Vec<String> {
        if self.search_columns.is_empty() { vec![self.name.clone()] } else { self.search_columns.clone() }
    }
}

/// The builder methods every column has, on a struct with a `base: ColumnBase`.
#[macro_export]
macro_rules! column_methods {
    ($type:ty) => {
        impl $type {
            #[must_use]
            pub fn label(mut self, label: impl Into<String>) -> Self {
                self.base.label = Some(label.into());
                self
            }

            #[must_use]
            pub fn hidden(mut self) -> Self {
                self.base.hidden = Some(std::sync::Arc::new(|_| true));
                self
            }

            /// Hidden for the scopes the condition accepts.
            #[must_use]
            pub fn hidden_when(mut self, condition: impl Fn(&$crate::Scope) -> bool + Send + Sync + 'static) -> Self {
                self.base.hidden = Some(std::sync::Arc::new(condition));
                self
            }

            /// Shown only for the scopes the condition accepts.
            #[must_use]
            pub fn visible_when(mut self, condition: impl Fn(&$crate::Scope) -> bool + Send + Sync + 'static) -> Self {
                self.base.hidden = Some(std::sync::Arc::new(move |scope| !condition(scope)));
                self
            }

            #[must_use]
            pub fn sortable(mut self) -> Self {
                self.base.sortable = true;
                self
            }

            /// Sorts by these columns (in order) instead of the column's own.
            #[must_use]
            pub fn sortable_by(mut self, columns: impl IntoIterator<Item = impl Into<String>>) -> Self {
                self.base.sortable = true;
                self.base.sort_columns = columns.into_iter().map(Into::into).collect();
                self
            }

            /// Searched by the table's search box.
            #[must_use]
            pub fn searchable(mut self) -> Self {
                self.base.searchable = true;
                self
            }

            /// Searches these columns (`slug`, `author.email`) instead of the column's own.
            #[must_use]
            pub fn searchable_in(mut self, columns: impl IntoIterator<Item = impl Into<String>>) -> Self {
                self.base.searchable = true;
                self.base.search_columns = columns.into_iter().map(Into::into).collect();
                self
            }

            /// `searchable(isIndividual: true, isGlobal: …)`: a search field of its own.
            #[must_use]
            pub fn searchable_individually(mut self, global: bool) -> Self {
                self.base.searchable = true;
                self.base.individual_search = true;
                self.base.global_search = global;
                self
            }

            /// Splits the column's own search into words, each of which must match.
            #[must_use]
            pub fn split_individual_search_terms(mut self, split: bool) -> Self {
                self.base.split_individual_search = Some(split);
                self
            }

            /// Can be hidden from the column manager.
            #[must_use]
            pub fn toggleable(mut self) -> Self {
                self.base.toggleable = true;
                self
            }

            /// Toggleable and hidden until the user shows it.
            #[must_use]
            pub fn toggled_hidden_by_default(mut self) -> Self {
                self.base.toggleable = true;
                self.base.toggled_hidden_by_default = true;
                self
            }

            /// `start`, `center`, `end` or `justify`.
            #[must_use]
            pub fn alignment(mut self, alignment: impl Into<String>) -> Self {
                self.base.alignment = Some(alignment.into());
                self
            }

            #[must_use]
            pub fn align_start(self) -> Self {
                self.alignment("start")
            }

            #[must_use]
            pub fn align_center(self) -> Self {
                self.alignment("center")
            }

            #[must_use]
            pub fn align_end(self) -> Self {
                self.alignment("end")
            }

            /// `start`, `center` (the default) or `end`.
            #[must_use]
            pub fn vertical_alignment(mut self, alignment: impl Into<String>) -> Self {
                self.base.vertical_alignment = Some(alignment.into());
                self
            }

            #[must_use]
            pub fn width(mut self, width: impl Into<String>) -> Self {
                self.base.width = Some(width.into());
                self
            }

            #[must_use]
            pub fn grow(mut self, grow: bool) -> Self {
                self.base.grow = grow;
                self
            }

            #[must_use]
            pub fn wrap_header(mut self) -> Self {
                self.base.wrap_header = true;
                self
            }

            /// Shown from a breakpoint up (`sm`, `md`, `lg`, `xl`, `2xl`).
            #[must_use]
            pub fn visible_from(mut self, breakpoint: impl Into<String>) -> Self {
                self.base.visible_from = Some(breakpoint.into());
                self
            }

            /// Hidden from a breakpoint up.
            #[must_use]
            pub fn hidden_from(mut self, breakpoint: impl Into<String>) -> Self {
                self.base.hidden_from = Some(breakpoint.into());
                self
            }

            #[must_use]
            pub fn header_tooltip(mut self, tooltip: impl Into<String>) -> Self {
                self.base.header_tooltip = Some(tooltip.into());
                self
            }

            /// Attributes of the header cell (`class` is merged by the renderer).
            #[must_use]
            pub fn extra_header_attributes(mut self, attributes: serde_json::Value) -> Self {
                if let serde_json::Value::Object(attributes) = attributes {
                    $crate::html::merge_attributes(&mut self.base.extra_header_attributes, attributes);
                }
                self
            }

            /// Attributes of every cell, merged with earlier ones.
            #[must_use]
            pub fn extra_cell_attributes(mut self, attributes: serde_json::Value) -> Self {
                if let serde_json::Value::Object(attributes) = attributes {
                    self.base.extra_cell_attributes.push($crate::tables::PerRow::Fixed(attributes));
                }
                self
            }

            /// Attributes per record: `extra_cell_attributes_using(|cell| json!({…}))`.
            #[must_use]
            pub fn extra_cell_attributes_using(mut self, attributes: impl Fn(&$crate::tables::Cell) -> serde_json::Value + Send + Sync + 'static) -> Self {
                self.base.extra_cell_attributes.push($crate::tables::PerRow::Each(std::sync::Arc::new(move |cell| match attributes(cell) {
                    serde_json::Value::Object(map) => map,
                    _ => serde_json::Map::new(),
                })));
                self
            }

            /// Links every cell to a URL (unsafe URLs are dropped).
            #[must_use]
            pub fn url(mut self, url: impl Into<String>) -> Self {
                self.base.url = Some($crate::tables::PerRow::Fixed(Some(url.into())));
                self
            }

            /// A URL per record: `url_using(|cell| Some(format!("/posts/{}", cell.record.key_string())))`.
            #[must_use]
            pub fn url_using(mut self, url: impl Fn(&$crate::tables::Cell) -> Option<String> + Send + Sync + 'static) -> Self {
                self.base.url = Some($crate::tables::PerRow::Each(std::sync::Arc::new(url)));
                self
            }

            #[must_use]
            pub fn open_url_in_new_tab(mut self) -> Self {
                self.base.open_url_in_new_tab = true;
                self
            }

            /// Clicking the cell runs a record action of the table.
            #[must_use]
            pub fn action(mut self, name: impl Into<String>) -> Self {
                self.base.action = Some(name.into());
                self
            }

            #[must_use]
            pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
                self.base.tooltip = Some($crate::tables::PerRow::Fixed(Some(tooltip.into())));
                self
            }

            #[must_use]
            pub fn tooltip_using(mut self, tooltip: impl Fn(&$crate::tables::Cell) -> Option<String> + Send + Sync + 'static) -> Self {
                self.base.tooltip = Some($crate::tables::PerRow::Each(std::sync::Arc::new(tooltip)));
                self
            }

            /// Drops the cell's URL and action for the records the condition accepts.
            #[must_use]
            pub fn disabled_click_when(mut self, condition: impl Fn(&$crate::tables::Cell) -> bool + Send + Sync + 'static) -> Self {
                self.base.disabled_click = Some($crate::tables::PerRow::Each(std::sync::Arc::new(condition)));
                self
            }

            #[must_use]
            pub fn disabled_click(mut self) -> Self {
                self.base.disabled_click = Some($crate::tables::PerRow::Fixed(true));
                self
            }

            /// Computes the state instead of reading the attribute.
            #[must_use]
            pub fn get_state_using(mut self, state: impl Fn(&$crate::tables::Cell) -> serde_json::Value + Send + Sync + 'static) -> Self {
                self.base.get_state_using = Some(std::sync::Arc::new(state));
                self
            }

            /// The same state for every record.
            #[must_use]
            pub fn state(mut self, state: impl Into<serde_json::Value>) -> Self {
                let state = state.into();
                self.base.get_state_using = Some(std::sync::Arc::new(move |_| state.clone()));
                self
            }

            /// The state when the attribute is blank.
            #[must_use]
            pub fn default(mut self, state: impl Into<serde_json::Value>) -> Self {
                self.base.default = Some(state.into());
                self
            }

            /// Summaries below the column (`Sum`, `Average`, `Count`, `Range`).
            #[must_use]
            pub fn summarize(mut self, summarizers: impl IntoIterator<Item = $crate::tables::Summarizer>) -> Self {
                self.base.summarizers.extend(summarizers);
                self
            }
        }
    };
}

/// `columns![TextColumn::make("title"), …]`
#[macro_export]
macro_rules! columns {
    ($($column:expr),* $(,)?) => {
        vec![$(Box::new($column) as Box<dyn $crate::tables::Column>),*]
    };
}
