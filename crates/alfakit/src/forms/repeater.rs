//! `Repeater` (a list of items, each the same fields) and `Builder` (a list of typed blocks,
//! `{type, data}`), stored as JSON.
//!
//! Item fields are defined once with paths relative to the item (`name`); each item renders
//! them with absolute paths (`items.0.name`) and the template with `items.__INDEX__.name`.
//! Inside an item, the fields' scope state is the item's state, so conditions read sibling
//! values by their relative path (`scope.get("type")`), like PHP's `$get` in an item.
//! Adding, deleting, moving and cloning items happens in the browser.

use std::sync::Arc;

use laravel::validation::Rule;
use serde_json::{Map, Value, json};

use super::base::{FieldBase, flag, truthy};
use super::options::Options;
use super::rules::{Count, In, IsArray};
use super::state::{StateUpdate, set_path};
use crate::component::{self, Component, Field};
use crate::record::Record;
use crate::scope::Scope;
use crate::validation::FieldRules;
use crate::{field_common, field_methods};

const TEMPLATE_INDEX: &str = "__INDEX__";

/// The UI strings of this module.
mod text {
    /// The default add button label, `forms.repeater.add` or `forms.builder.add` in the
    /// request's language: `Add to {label}`.
    pub fn add_to(scope: &crate::scope::Scope, key: &str, label: &str) -> String {
        let mut words = label.split(' ');
        let first = words.next().unwrap_or_default();
        // Labels::forSentence: lower-case the first word unless it is an acronym.
        let first = if first.len() > 1 && first == first.to_uppercase() { first.to_owned() } else { first.to_lowercase() };
        let rest: Vec<&str> = words.collect();
        let sentence = if rest.is_empty() { first } else { format!("{first} {}", rest.join(" ")) };

        scope.t_with(key, &[("label", &sentence)])
    }
}

/// Prefixes every `statePath` (and the matching `key`) in a rendered schema with `prefix.`.
pub(crate) fn prefix_paths(value: &mut Value, prefix: &str) {
    match value {
        Value::Object(object) => {
            if let Some(Value::String(path)) = object.get("statePath").cloned().as_ref() {
                let absolute = format!("{prefix}.{path}");

                if object.get("key").and_then(Value::as_str) == Some(path.as_str()) {
                    object.insert("key".into(), json!(absolute));
                }

                object.insert("statePath".into(), json!(absolute));
            }

            for (_, child) in object.iter_mut() {
                if child.is_object() || child.is_array() {
                    prefix_paths(child, prefix);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| prefix_paths(item, prefix)),
        _ => {}
    }
}

/// A stored list of items (JSON array, JSON text, or a map keyed by item keys) as a list.
fn items_of(value: Option<&Value>) -> Vec<Value> {
    match value {
        Some(Value::Array(items)) => items.clone(),
        Some(Value::Object(map)) => map.values().cloned().collect(),
        Some(Value::String(text)) => match serde_json::from_str::<Value>(text) {
            Ok(value @ (Value::Array(_) | Value::Object(_))) => items_of(Some(&value)),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// The scope an item's fields are built and evaluated in: the item's state.
fn item_scope(scope: &Scope, state: &Value) -> Scope {
    scope.clone().with_state(state.as_object().cloned().unwrap_or_default())
}

/// Renders item components with absolute paths under `prefix`.
fn render(components: &[Box<dyn Component>], scope: &Scope, prefix: &str) -> Value {
    let mut schema = Value::Array(component::schemas(components, scope));
    prefix_paths(&mut schema, prefix);
    schema
}

/// The default state of an item: each field's default.
fn template_state(components: &[Box<dyn Component>], scope: &Scope) -> Map<String, Value> {
    let empty = scope.clone().with_state(Map::new());
    let mut state = Map::new();

    for field in component::fields(components, &empty) {
        set_path(&mut state, field.state_path(), field.default_state(&empty));
    }

    state
}

/// An item's state from stored data: each field hydrated from it.
fn hydrate_item(components: &[Box<dyn Component>], scope: &Scope, data: &Value) -> Map<String, Value> {
    let record = Record::new(Value::Null, data.as_object().cloned().unwrap_or_default());
    let scope = item_scope(scope, data);
    let mut state = Map::new();

    for field in component::fields(components, &scope) {
        set_path(&mut state, field.state_path(), field.hydrate_in(&record, &scope));
    }

    state
}

/// An item's saved data: each enabled field dehydrated.
fn dehydrate_item(components: &[Box<dyn Component>], scope: &Scope, data: &Value) -> Map<String, Value> {
    let scope = item_scope(scope, data);
    let mut saved = Map::new();

    for field in component::fields(components, &scope) {
        if field.is_disabled(&scope) {
            continue;
        }

        let value = data.as_object().and_then(|item| super::state::get_path(item, field.state_path())).cloned().unwrap_or(Value::Null);

        if let Some(value) = field.dehydrate(value, &scope) {
            set_path(&mut saved, field.state_path(), value);
        }
    }

    saved
}

/// The rules of an item's fields, by path relative to the list (`0.name`).
fn item_rules(components: &[Box<dyn Component>], scope: &Scope, data: &Value, prefix: &str, into: &mut FieldRules) {
    let scope = item_scope(scope, data);

    for field in component::fields(components, &scope) {
        if !field.is_disabled(&scope) {
            into.nest(format!("{prefix}.{}", field.state_path()), field.rules(&scope));
        }
    }
}

/// Runs `afterStateUpdated` of the item field `update.path` points at (`items.0.name`).
fn item_state_updated(components: &[Box<dyn Component>], update: &mut StateUpdate<'_>, list: &str, data_segment: Option<&str>) {
    let Some(rest) = update.path.strip_prefix(&format!("{list}.")) else { return };
    let Some((index, relative)) = rest.split_once('.') else { return };
    let relative = match data_segment {
        Some(segment) => match relative.strip_prefix(&format!("{segment}.")) {
            Some(relative) => relative,
            None => return,
        },
        None => relative,
    };
    let container = match data_segment {
        Some(segment) => format!("{list}.{index}.{segment}"),
        None => format!("{list}.{index}"),
    };
    let item = super::state::get_path(update.state, &container).cloned().unwrap_or(Value::Null);
    let scope = item_scope(update.scope, &item);
    let fields = component::fields(components, &scope);
    let field = fields.iter().find(|field| field.state_path() == relative).or_else(|| fields.iter().find(|field| relative.starts_with(&format!("{}.", field.state_path()))));

    if let Some(field) = field {
        let previous = std::mem::replace(&mut update.container, container);
        field.after_state_updated(update);
        update.container = previous;
    }
}

/// Item-list options shared by `Repeater` and `Builder`.
#[derive(Clone)]
struct ListOptions {
    min_items: Option<usize>,
    max_items: Option<usize>,
    addable: bool,
    deletable: bool,
    reorderable: bool,
    reorderable_with_buttons: bool,
    reorderable_with_drag_and_drop: bool,
    cloneable: bool,
    collapsible: bool,
    collapsed: bool,
    add_action_label: Option<String>,
    add_action_alignment: Option<String>,
    item_numbers: bool,
    default_items: usize,
    virtualize_threshold: u32,
    virtualize_estimate_size: Option<u32>,
}

impl ListOptions {
    fn new(default_items: usize) -> Self {
        Self {
            min_items: None,
            max_items: None,
            addable: true,
            deletable: true,
            reorderable: true,
            reorderable_with_buttons: true,
            reorderable_with_drag_and_drop: true,
            cloneable: false,
            collapsible: false,
            collapsed: false,
            add_action_label: None,
            add_action_alignment: None,
            item_numbers: false,
            default_items,
            virtualize_threshold: 50,
            virtualize_estimate_size: None,
        }
    }

    fn controls(&self, scope: &Scope, add_key: &str, label: &str, props: &mut Map<String, Value>) {
        props.insert("minItems".into(), json!(self.min_items));
        props.insert("maxItems".into(), json!(self.max_items));
        props.insert("addable".into(), json!(self.addable));
        props.insert("deletable".into(), json!(self.deletable));
        props.insert("reorderable".into(), json!(self.reorderable));
        props.insert("reorderableWithButtons".into(), if self.reorderable_with_buttons { Value::Null } else { json!(false) });
        props.insert("reorderableWithDragAndDrop".into(), if self.reorderable_with_drag_and_drop { Value::Null } else { json!(false) });
        props.insert("cloneable".into(), truthy(self.cloneable));
        props.insert("collapsible".into(), truthy(self.collapsible));
        props.insert("collapsed".into(), truthy(self.collapsed));
        props.insert("addActionLabel".into(), json!(self.add_action_label.clone().unwrap_or_else(|| text::add_to(scope, add_key, label))));
        props.insert("addActionAlignment".into(), json!(self.add_action_alignment));
        props.insert("itemNumbers".into(), truthy(self.item_numbers));
    }

    fn virtualize(&self) -> Value {
        let mut virtualize = json!({ "threshold": self.virtualize_threshold });

        if let Some(size) = self.virtualize_estimate_size {
            virtualize["estimateSize"] = json!(size);
        }

        virtualize
    }

    fn rules(&self, rules: &mut FieldRules) {
        rules.add("array", Rule::custom(IsArray));

        if let Some(count) = self.min_items {
            rules.add(format!("min:{count}"), Rule::custom(Count { count, min: true }));
        }

        if let Some(count) = self.max_items {
            rules.add(format!("max:{count}"), Rule::custom(Count { count, min: false }));
        }
    }
}

/// The item-list builder methods of `Repeater` and `Builder`.
macro_rules! list_methods {
    ($type:ty) => {
        impl $type {
            /// Sets `min_items` (min items).
            #[must_use]
            pub fn min_items(mut self, count: usize) -> Self {
                self.list.min_items = Some(count);
                self
            }

            /// Sets `max_items` (max items).
            #[must_use]
            pub fn max_items(mut self, count: usize) -> Self {
                self.list.max_items = Some(count);
                self
            }

            /// Sets `addable` (addable).
            #[must_use]
            pub fn addable(mut self, addable: bool) -> Self {
                self.list.addable = addable;
                self
            }

            /// Sets `deletable` (deletable).
            #[must_use]
            pub fn deletable(mut self, deletable: bool) -> Self {
                self.list.deletable = deletable;
                self
            }

            /// Sets `reorderable` (reorderable).
            #[must_use]
            pub fn reorderable(mut self, reorderable: bool) -> Self {
                self.list.reorderable = reorderable;
                self
            }

            /// Move up / down buttons on each item.
            #[must_use]
            pub fn reorderable_with_buttons(mut self, buttons: bool) -> Self {
                self.list.reorderable_with_buttons = buttons;
                if buttons {
                    self.list.reorderable = true;
                }
                self
            }

            /// Sets `reorderable_with_drag_and_drop` (reorderable with drag and drop).
            #[must_use]
            pub fn reorderable_with_drag_and_drop(mut self, drag: bool) -> Self {
                self.list.reorderable_with_drag_and_drop = drag;
                self
            }

            /// Sets `cloneable` (cloneable).
            #[must_use]
            pub fn cloneable(mut self) -> Self {
                self.list.cloneable = true;
                self
            }

            /// Sets `collapsible` (collapsible).
            #[must_use]
            pub fn collapsible(mut self) -> Self {
                self.list.collapsible = true;
                self
            }

            /// Items start collapsed.
            #[must_use]
            pub fn collapsed(mut self) -> Self {
                self.list.collapsible = true;
                self.list.collapsed = true;
                self
            }

            /// Sets `add_action_label` (add action label).
            #[must_use]
            pub fn add_action_label(mut self, label: impl Into<String>) -> Self {
                self.list.add_action_label = Some(label.into());
                self
            }

            /// `"start"`, `"center"` or `"end"`.
            #[must_use]
            pub fn add_action_alignment(mut self, alignment: impl Into<String>) -> Self {
                self.list.add_action_alignment = Some(alignment.into());
                self
            }

            /// Sets `item_numbers` (item numbers).
            #[must_use]
            pub fn item_numbers(mut self) -> Self {
                self.list.item_numbers = true;
                self
            }

            /// The number of items a new record starts with.
            #[must_use]
            pub fn default_items(mut self, count: usize) -> Self {
                self.list.default_items = count;
                self
            }

            /// Renders only the visible items of long lists (from `threshold` items).
            #[must_use]
            pub fn virtualize_threshold(mut self, threshold: u32) -> Self {
                self.list.virtualize_threshold = threshold;
                self
            }

            /// The estimated height of an item, in pixels, for virtualised lists.
            #[must_use]
            pub fn virtualize_estimate_size(mut self, size: u32) -> Self {
                self.list.virtualize_estimate_size = Some(size);
                self
            }
        }
    };
}

// ---------------------------------------------------------------- Repeater

/// A header of the repeater's table layout (`table()`), for the field at the same position.
#[derive(Clone, Default)]
pub struct TableColumn {
    label: String,
    hidden_label: bool,
    required: Option<bool>,
    width: Option<String>,
    alignment: Option<String>,
    wrap_header: bool,
}

impl TableColumn {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(label: impl Into<String>) -> Self {
        Self { label: label.into(), ..Self::default() }
    }

    /// Sets `mark_as_required` (mark as required).
    #[must_use]
    pub fn mark_as_required(mut self) -> Self {
        self.required = Some(true);
        self
    }

    /// A CSS width (`"60%"`, `"8rem"`).
    #[must_use]
    pub fn width(mut self, width: impl Into<String>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// `"start"`, `"center"` or `"end"`.
    #[must_use]
    pub fn alignment(mut self, alignment: impl Into<String>) -> Self {
        self.alignment = Some(alignment.into());
        self
    }

    /// Sets `hidden_header_label` (hidden header label).
    #[must_use]
    pub fn hidden_header_label(mut self) -> Self {
        self.hidden_label = true;
        self
    }

    /// Sets `wrap_header` (wrap header).
    #[must_use]
    pub fn wrap_header(mut self) -> Self {
        self.wrap_header = true;
        self
    }

    fn schema(&self, name: Option<&str>, required: bool) -> Value {
        let mut object = Map::new();
        object.insert("label".into(), json!(self.label));
        if let Some(name) = name {
            object.insert("name".into(), json!(name));
        }
        flag(&mut object, "hiddenLabel", self.hidden_label);
        flag(&mut object, "required", self.required.unwrap_or(required));
        if let Some(width) = &self.width {
            object.insert("width".into(), json!(width));
        }
        if let Some(alignment) = &self.alignment {
            object.insert("alignment".into(), json!(alignment));
        }
        flag(&mut object, "wrapHeader", self.wrap_header);
        Value::Object(object)
    }
}

/// The label of an item from its state (`itemLabel`).
pub type ItemLabel = Arc<dyn Fn(&Map<String, Value>, usize) -> Option<String> + Send + Sync>;

/// A list of items with the same fields.
pub struct Repeater {
    pub(crate) base: FieldBase,
    components: Vec<Box<dyn Component>>,
    list: ListOptions,
    columns: Option<Value>,
    simple: bool,
    grid: Option<Value>,
    table: Vec<TableColumn>,
    compact: bool,
    item_label: Option<ItemLabel>,
}

field_methods!(Repeater);
list_methods!(Repeater);

impl Repeater {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self { base: FieldBase::choice(name), components: Vec::new(), list: ListOptions::new(1), columns: None, simple: false, grid: None, table: Vec::new(), compact: false, item_label: None }
    }

    /// The fields of each item, with paths relative to the item.
    #[must_use]
    pub fn schema(mut self, components: Vec<Box<dyn Component>>) -> Self {
        self.components = components;
        self
    }

    /// A list of plain values edited with one field (`simple(TextInput::make("email"))`): the
    /// state is `["a@example.com"]`, the items show `{email: …}`.
    #[must_use]
    pub fn simple(mut self, field: impl Component) -> Self {
        self.components = vec![Box::new(field)];
        self.simple = true;
        self
    }

    /// Columns of each item's grid (default 1, 2 from `lg`).
    #[must_use]
    pub fn columns(mut self, columns: impl Into<Value>) -> Self {
        self.columns = Some(columns.into());
        self
    }

    /// Items side by side: `3`, or per breakpoint.
    #[must_use]
    pub fn grid(mut self, columns: impl Into<Value>) -> Self {
        self.grid = Some(match columns.into() {
            Value::Object(map) => Value::Object(map),
            other => json!({ "default": 1, "lg": other }),
        });
        self
    }

    /// Items as table rows, a header per field.
    #[must_use]
    pub fn table(mut self, columns: Vec<TableColumn>) -> Self {
        self.table = columns;
        self
    }

    /// Tighter table rows.
    #[must_use]
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// The label of each item from its state.
    #[must_use]
    pub fn item_label(mut self, label: impl Fn(&Map<String, Value>, usize) -> Option<String> + Send + Sync + 'static) -> Self {
        self.item_label = Some(Arc::new(label));
        self
    }

    fn simple_name(&self, scope: &Scope) -> Option<String> {
        if !self.simple {
            return None;
        }

        component::fields(&self.components, scope).first().map(|field| field.state_path().to_owned())
    }

    /// The items as the form holds them (objects; a simple repeater's values wrapped).
    fn items(&self, scope: &Scope) -> Vec<Value> {
        let simple = self.simple_name(scope);

        items_of(scope.get(self.base.path()))
            .into_iter()
            .map(|item| match (&simple, item) {
                (Some(name), Value::Object(map)) if map.contains_key(name) => Value::Object(map),
                (Some(name), value) => json!({ name.clone(): value }),
                (None, item) => item,
            })
            .collect()
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let path = self.base.path().to_owned();
        let items: Vec<Value> = self
            .items(scope)
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let label = self.item_label.as_ref().and_then(|label| label(item.as_object().unwrap_or(&Map::new()), index));

                json!({
                    "key": index.to_string(),
                    "label": label,
                    "schema": render(&self.components, &item_scope(scope, item), &format!("{path}.{index}")),
                })
            })
            .collect();

        let empty = scope.clone().with_state(Map::new());
        let table = if self.simple || self.table.is_empty() {
            Value::Null
        } else {
            let fields = component::fields(&self.components, &empty);
            Value::Array(
                self.table
                    .iter()
                    .enumerate()
                    .map(|(index, column)| {
                        let field = fields.get(index);
                        column.schema(field.map(|field| field.state_path()), field.is_some_and(|field| field.rules(&empty).required))
                    })
                    .collect(),
            )
        };

        let mut props = Map::new();
        props.insert("columns".into(), super::base::columns(self.columns.clone()));
        props.insert("items".into(), Value::Array(items));
        props.insert("template".into(), render(&self.components, &empty, &format!("{path}.{TEMPLATE_INDEX}")));
        props.insert("templateState".into(), map_or_list(template_state(&self.components, scope)));
        props.insert("simple".into(), truthy(self.simple));
        self.list.controls(scope, "forms.repeater.add", &self.base.label(), &mut props);
        props.insert("grid".into(), self.grid.clone().unwrap_or(Value::Null));
        props.insert("table".into(), table);
        props.insert("compact".into(), truthy(!self.simple && !self.table.is_empty() && self.compact));
        props.insert("virtualize".into(), self.list.virtualize());

        self.base.to_schema("Repeater", scope, props)
    }
}

impl Component for Repeater {
    fn schema(&self, scope: &Scope) -> Value {
        self.to_schema(scope)
    }

    fn as_field(&self) -> Option<&dyn Field> {
        Some(self)
    }

    fn is_visible(&self, scope: &Scope) -> bool {
        !self.base.hidden.get(scope)
    }
}

impl Field for Repeater {
    field_common!(without_updates);

    fn default_state(&self, scope: &Scope) -> Value {
        if let Some(default) = &self.base.default {
            return default.clone();
        }

        let template = Value::Object(template_state(&self.components, scope));

        Value::Array((0..self.list.default_items).map(|_| template.clone()).collect())
    }

    fn hydrate(&self, record: &Record) -> Value {
        let scope = Scope::new("", Default::default());
        let simple = self.simple_name(&scope);
        let items: Vec<Value> = items_of(record.get(self.base.path()))
            .into_iter()
            .map(|item| {
                let data = match &simple {
                    Some(name) if !item.is_object() => json!({ name.clone(): item }),
                    _ => item,
                };
                Value::Object(hydrate_item(&self.components, &scope, &data))
            })
            .collect();

        self.base.format(Value::Array(items))
    }

    fn dehydrate(&self, value: Value, scope: &Scope) -> Option<Value> {
        let simple = self.simple_name(scope);
        let items: Vec<Value> = items_of(Some(&value))
            .into_iter()
            .map(|item| {
                let data = match &simple {
                    Some(name) if !item.is_object() => json!({ name.clone(): item }),
                    _ => item,
                };
                let saved = dehydrate_item(&self.components, scope, &data);

                match &simple {
                    Some(name) => saved.get(name).cloned().unwrap_or(Value::Null),
                    None => Value::Object(saved),
                }
            })
            .collect();

        self.base.finish(Value::Array(items))
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        let items = self.items(scope);

        self.base.rules_with(scope, |rules| {
            self.list.rules(rules);

            for (index, item) in items.iter().enumerate() {
                item_rules(&self.components, scope, item, &index.to_string(), rules);
            }
        })
    }

    fn after_state_updated(&self, update: &mut StateUpdate<'_>) {
        if update.path == self.base.path() {
            self.base.call_after_state_updated(update);
            return;
        }

        item_state_updated(&self.components, update, self.base.path(), None);
    }

    fn nested_fields(&self) -> Vec<&dyn Field> {
        component::fields(&self.components, &Scope::new("", Default::default()))
    }
}

// ---------------------------------------------------------------- Builder

/// A kind of block of a `Builder`.
pub struct Block {
    name: String,
    label: Option<String>,
    icon: Option<String>,
    description: Option<String>,
    group: Option<String>,
    columns: Option<Value>,
    max_items: Option<usize>,
    preview_component: Option<String>,
    components: Vec<Box<dyn Component>>,
    item_label: Option<ItemLabel>,
    summary: Option<ItemLabel>,
    preview: Option<ItemLabel>,
}

/// A map, or `[]` when empty (PHP's empty array).
fn map_or_list(map: Map<String, Value>) -> Value {
    if map.is_empty() { json!([]) } else { Value::Object(map) }
}

impl Block {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            label: None,
            icon: None,
            description: None,
            group: None,
            columns: None,
            max_items: None,
            preview_component: None,
            components: Vec::new(),
            item_label: None,
            summary: None,
            preview: None,
        }
    }

    /// A one-line summary of each block from its data, shown when collapsed.
    #[must_use]
    pub fn summary(mut self, summary: impl Fn(&Map<String, Value>, usize) -> Option<String> + Send + Sync + 'static) -> Self {
        self.summary = Some(Arc::new(summary));
        self
    }

    /// HTML previewing each block from its data (`blockPreviews()`); escape what you insert.
    #[must_use]
    pub fn preview(mut self, preview: impl Fn(&Map<String, Value>, usize) -> Option<String> + Send + Sync + 'static) -> Self {
        self.preview = Some(Arc::new(preview));
        self
    }

    /// The block's fields, with paths relative to its data.
    #[must_use]
    pub fn schema(mut self, components: Vec<Box<dyn Component>>) -> Self {
        self.components = components;
        self
    }

    /// Sets `label` (label).
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets `icon` (icon).
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Shown under the label in the block picker.
    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The picker's group heading.
    #[must_use]
    pub fn group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// Sets `columns` (columns).
    #[must_use]
    pub fn columns(mut self, columns: impl Into<Value>) -> Self {
        self.columns = Some(columns.into());
        self
    }

    /// The most blocks of this kind.
    #[must_use]
    pub fn max_items(mut self, count: usize) -> Self {
        self.max_items = Some(count);
        self
    }

    /// A registered frontend component that previews the block (`blockPreviews()`).
    #[must_use]
    pub fn preview_component(mut self, component: impl Into<String>) -> Self {
        self.preview_component = Some(component.into());
        self
    }

    /// The label of each block from its data.
    #[must_use]
    pub fn item_label(mut self, label: impl Fn(&Map<String, Value>, usize) -> Option<String> + Send + Sync + 'static) -> Self {
        self.item_label = Some(Arc::new(label));
        self
    }

    fn label_text(&self) -> String {
        self.label.clone().unwrap_or_else(|| super::base::label_from_name(&self.name))
    }

    fn icon_text(&self) -> Value {
        json!(self.icon.as_deref().map(crate::icons::resolve))
    }

    fn block_columns(&self) -> Value {
        match &self.columns {
            None => json!({ "default": 1 }),
            Some(Value::Object(map)) => Value::Object(map.clone()),
            Some(other) => json!({ "default": 1, "lg": other }),
        }
    }
}

/// A list of typed blocks: `[{type: "heading", data: {…}}, …]`.
pub struct Builder {
    pub(crate) base: FieldBase,
    blocks: Vec<Block>,
    list: ListOptions,
    columns: Option<Value>,
    block_numbers: bool,
    block_icons: bool,
    block_labels: bool,
    block_actions_menu: bool,
    block_picker_columns: Option<Value>,
    block_picker_width: Option<String>,
    searchable: bool,
    search_debounce: Option<u64>,
    search_prompt: Option<String>,
    no_search_results_message: Option<String>,
    block_previews: bool,
    interactive_previews: bool,
}

field_methods!(Builder);
list_methods!(Builder);

impl Builder {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            base: FieldBase::choice(name),
            blocks: Vec::new(),
            list: ListOptions::new(0),
            columns: None,
            block_numbers: true,
            block_icons: false,
            block_labels: true,
            block_actions_menu: false,
            block_picker_columns: None,
            block_picker_width: None,
            searchable: false,
            search_debounce: None,
            search_prompt: None,
            no_search_results_message: None,
            block_previews: false,
            interactive_previews: false,
        }
    }

    /// Sets `blocks` (blocks).
    #[must_use]
    pub fn blocks(mut self, blocks: Vec<Block>) -> Self {
        self.blocks = blocks;
        self
    }

    /// Sets `columns` (columns).
    #[must_use]
    pub fn columns(mut self, columns: impl Into<Value>) -> Self {
        self.columns = Some(columns.into());
        self
    }

    /// Sets `block_numbers` (block numbers).
    #[must_use]
    pub fn block_numbers(mut self, shown: bool) -> Self {
        self.block_numbers = shown;
        self
    }

    /// Sets `block_icons` (block icons).
    #[must_use]
    pub fn block_icons(mut self) -> Self {
        self.block_icons = true;
        self
    }

    /// Sets `block_labels` (block labels).
    #[must_use]
    pub fn block_labels(mut self, shown: bool) -> Self {
        self.block_labels = shown;
        self
    }

    /// Item actions in a menu.
    #[must_use]
    pub fn block_actions_menu(mut self) -> Self {
        self.block_actions_menu = true;
        self
    }

    /// Columns of the block picker (from `sm`), or per breakpoint.
    #[must_use]
    pub fn block_picker_columns(mut self, columns: impl Into<Value>) -> Self {
        self.block_picker_columns = Some(match columns.into() {
            Value::Object(map) => Value::Object(map),
            other => json!({ "default": 1, "sm": other }),
        });
        self
    }

    /// `"sm"`, `"md"`, `"lg"`, `"xl"`, … (`Width`).
    #[must_use]
    pub fn block_picker_width(mut self, width: impl Into<String>) -> Self {
        self.block_picker_width = Some(width.into());
        self
    }

    /// A search box in the block picker.
    #[must_use]
    pub fn searchable(mut self) -> Self {
        self.searchable = true;
        self
    }

    /// Sets `search_debounce` (search debounce).
    #[must_use]
    pub fn search_debounce(mut self, milliseconds: u64) -> Self {
        self.search_debounce = Some(milliseconds);
        self
    }

    /// Sets `search_prompt` (search prompt).
    #[must_use]
    pub fn search_prompt(mut self, prompt: impl Into<String>) -> Self {
        self.search_prompt = Some(prompt.into());
        self
    }

    /// Sets `no_search_results_message` (no search results message).
    #[must_use]
    pub fn no_search_results_message(mut self, message: impl Into<String>) -> Self {
        self.no_search_results_message = Some(message.into());
        self
    }

    /// Items show their block's preview component; `interactive` keeps it clickable.
    #[must_use]
    pub fn block_previews(mut self, interactive: bool) -> Self {
        self.block_previews = true;
        self.interactive_previews = interactive;
        self
    }

    fn block(&self, name: &str) -> Option<&Block> {
        self.blocks.iter().find(|block| block.name == name)
    }

    fn items(&self, scope: &Scope) -> Vec<Value> {
        items_of(scope.get(self.base.path()))
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let path = self.base.path().to_owned();
        let empty = scope.clone().with_state(Map::new());

        let items: Vec<Value> = self
            .items(scope)
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                let kind = item.get("type").and_then(Value::as_str)?;
                let block = self.block(kind)?;
                let data = item.get("data").cloned().unwrap_or_else(|| json!({}));
                let label = block.item_label.as_ref().and_then(|label| label(data.as_object().unwrap_or(&Map::new()), index)).unwrap_or_else(|| block.label_text());
                let mut object = Map::new();

                object.insert("key".into(), json!(index.to_string()));
                object.insert("type".into(), json!(kind));
                object.insert("label".into(), json!(label));
                let fields = data.as_object().cloned().unwrap_or_default();
                if let Some(summary) = block.summary.as_ref().and_then(|summary| summary(&fields, index)) {
                    object.insert("summary".into(), json!(summary));
                }
                object.insert("icon".into(), block.icon_text());
                object.insert("columns".into(), block.block_columns());
                object.insert("schema".into(), render(&block.components, &item_scope(scope, &data), &format!("{path}.{index}.data")));

                if self.block_previews {
                    if let Some(preview) = block.preview.as_ref().and_then(|preview| preview(&fields, index)) {
                        object.insert("preview".into(), json!(preview));
                    }
                    if let Some(component) = &block.preview_component {
                        object.insert("previewComponent".into(), json!(component));
                    }
                }

                Some(Value::Object(object))
            })
            .collect();

        let blocks: Vec<Value> = self
            .blocks
            .iter()
            .map(|block| {
                let mut object = Map::new();

                object.insert("name".into(), json!(block.name));
                object.insert("label".into(), json!(block.label_text()));
                object.insert("icon".into(), block.icon_text());
                if let Some(description) = &block.description {
                    object.insert("description".into(), json!(description));
                }
                if let Some(group) = &block.group {
                    object.insert("group".into(), json!(group));
                }
                if let Some(count) = block.max_items {
                    object.insert("maxItems".into(), json!(count));
                }
                object.insert("columns".into(), block.block_columns());
                object.insert("schema".into(), render(&block.components, &empty, &format!("{path}.{TEMPLATE_INDEX}.data")));
                object.insert("state".into(), json!({ "type": block.name, "data": map_or_list(template_state(&block.components, scope)) }));
                if self.block_previews
                    && let Some(component) = &block.preview_component
                {
                    object.insert("previewComponent".into(), json!(component));
                }
                if block.summary.is_some() {
                    object.insert("summary".into(), json!(true));
                }

                Value::Object(object)
            })
            .collect();

        let mut props = Map::new();
        props.insert("columns".into(), super::base::columns(self.columns.clone()));
        props.insert("items".into(), Value::Array(items));
        props.insert("blocks".into(), Value::Array(blocks));
        props.insert("blockPickerColumns".into(), self.block_picker_columns.clone().unwrap_or(Value::Null));
        props.insert("blockPickerWidth".into(), json!(self.block_picker_width));
        props.insert("blockSearch".into(), truthy(self.searchable));
        props.insert("blockSearchDebounce".into(), if self.searchable { json!(self.search_debounce) } else { Value::Null });
        props.insert("blockSearchPrompt".into(), if self.searchable { json!(self.search_prompt) } else { Value::Null });
        props.insert("blockNoSearchResultsMessage".into(), if self.searchable { json!(self.no_search_results_message) } else { Value::Null });
        props.insert("blockNumbers".into(), json!(self.block_numbers));
        props.insert("blockIcons".into(), truthy(self.block_icons));
        props.insert("blockLabels".into(), json!(self.block_labels));
        props.insert("blockActionsMenu".into(), truthy(self.block_actions_menu));
        props.insert("blockPreviews".into(), truthy(self.block_previews));
        props.insert("interactivePreviews".into(), truthy(self.block_previews && self.interactive_previews));
        self.list.controls(scope, "forms.builder.add", &self.base.label(), &mut props);
        props.insert("virtualize".into(), self.list.virtualize());

        self.base.to_schema("Builder", scope, props)
    }
}

impl Component for Builder {
    fn schema(&self, scope: &Scope) -> Value {
        self.to_schema(scope)
    }

    fn as_field(&self) -> Option<&dyn Field> {
        Some(self)
    }

    fn is_visible(&self, scope: &Scope) -> bool {
        !self.base.hidden.get(scope)
    }
}

/// No more blocks of each kind than its `max_items`: `(block, max, message)`.
struct BlockLimits(Vec<(String, usize, String)>);

impl laravel::validation::ValidationRule for BlockLimits {
    async fn validate(&self, field: &laravel::validation::Field<'_>) -> Result<(), laravel::validation::RuleError> {
        let Some(laravel::validation::InputValue::Array(items)) = field.value else { return Ok(()) };

        for (name, max, message) in &self.0 {
            let count = items.iter().filter(|item| item.get("type").and_then(|kind| kind.as_str()) == Some(name.as_str())).count();

            if count > *max {
                return Err(field.reject(message.as_str()));
            }
        }

        Ok(())
    }
}

impl Field for Builder {
    field_common!(without_updates);

    fn default_state(&self, scope: &Scope) -> Value {
        if let Some(default) = &self.base.default {
            return default.clone();
        }

        // Builders start empty (`defaultItems()` needs a block type; PHP adds none either).
        let _ = scope;
        json!([])
    }

    fn hydrate(&self, record: &Record) -> Value {
        let scope = Scope::new("", Default::default());
        let items: Vec<Value> = items_of(record.get(self.base.path()))
            .into_iter()
            .filter_map(|item| {
                let kind = item.get("type").and_then(Value::as_str)?.to_owned();
                let block = self.block(&kind)?;
                let data = item.get("data").cloned().unwrap_or_else(|| json!({}));

                Some(json!({ "type": kind, "data": hydrate_item(&block.components, &scope, &data) }))
            })
            .collect();

        self.base.format(Value::Array(items))
    }

    fn dehydrate(&self, value: Value, scope: &Scope) -> Option<Value> {
        let items: Vec<Value> = items_of(Some(&value))
            .into_iter()
            .filter_map(|item| {
                let kind = item.get("type").and_then(Value::as_str)?.to_owned();
                let block = self.block(&kind)?;
                let data = item.get("data").cloned().unwrap_or_else(|| json!({}));

                Some(json!({ "type": kind, "data": dehydrate_item(&block.components, scope, &data) }))
            })
            .collect();

        self.base.finish(Value::Array(items))
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        let items = self.items(scope);
        let mut types = Options::default();
        types.set(self.blocks.iter().map(|block| (block.name.clone(), block.label_text())));

        self.base.rules_with(scope, |rules| {
            self.list.rules(rules);

            let limits: Vec<(String, usize, String)> = self
                .blocks
                .iter()
                .filter_map(|block| block.max_items.map(|max| (block.name.clone(), max, scope.choice("forms.builder.block_max_items", max as i64, &[("block", &block.label_text())]))))
                .collect();

            if !limits.is_empty() {
                rules.push(Rule::custom(BlockLimits(limits)));
            }

            for (index, item) in items.iter().enumerate() {
                let data = item.get("data").cloned().unwrap_or_else(|| json!({}));

                if let Some(block) = item.get("type").and_then(Value::as_str).and_then(|kind| self.block(kind)) {
                    item_rules(&block.components, scope, &data, &format!("{index}.data"), rules);
                }

                let mut whole = FieldRules { omit_presence: true, ..FieldRules::default() };
                whole.add("array", Rule::custom(IsArray));
                rules.nest(index.to_string(), whole);

                let mut kind = FieldRules { required: true, label: Some("type".into()), ..FieldRules::default() };
                kind.add("string", Rule::string());
                kind.add(types.in_rule_name(), Rule::custom(In(types.enabled_values())));
                rules.nest(format!("{index}.type"), kind);

                let mut data_rules = FieldRules { nullable: true, ..FieldRules::default() };
                data_rules.add("array", Rule::custom(IsArray));
                rules.nest(format!("{index}.data"), data_rules);
            }
        })
    }

    fn after_state_updated(&self, update: &mut StateUpdate<'_>) {
        if update.path == self.base.path() {
            self.base.call_after_state_updated(update);
            return;
        }

        let list = self.base.path().to_owned();
        let Some(rest) = update.path.strip_prefix(&format!("{list}.")) else { return };
        let index = rest.split('.').next().unwrap_or_default().to_owned();
        let kind = super::state::get_path(update.state, &format!("{list}.{index}.type")).and_then(Value::as_str).map(str::to_owned);

        if let Some(block) = kind.as_deref().and_then(|kind| self.block(kind)) {
            item_state_updated(&block.components, update, &list, Some("data"));
        }
    }

    fn nested_fields(&self) -> Vec<&dyn Field> {
        let scope = Scope::new("", Default::default());

        self.blocks.iter().flat_map(|block| component::fields(&block.components, &scope)).collect()
    }
}
