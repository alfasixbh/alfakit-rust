//! What every entry shares (PHP's `Infolists\Components\Entry`): the name its state is read
//! from, label, URL, tooltip, helper text, hint, placeholder, alignment, content slots and
//! hint actions, on top of the schema component keys.

use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::actions::Action;
use crate::component::Container;
use crate::html::{self, Content};
use crate::layout::{LayoutBase, Slot, Spec};
use crate::record::Record;
use crate::scope::Scope;

/// A value computed from the scope (`->state(fn ($record) => …)`).
pub type StateFn = Arc<dyn Fn(&Scope) -> Value + Send + Sync>;

/// What a per-item callback (color, icon, URL, `format_state_using`) is evaluated with.
pub struct Item<'a> {
    /// The state: the item of a list, or the whole state.
    pub state: &'a Value,
    /// The page's record.
    pub record: Option<&'a Record>,
    /// For a relationship list (`tags.name`): the related record this item comes from.
    pub related: Option<&'a Value>,
    /// `scope`.
    pub scope: &'a Scope,
}

/// A text option given as a value or computed per item.
pub type ItemFn = Arc<dyn Fn(&Item<'_>) -> Option<String> + Send + Sync>;

/// A string option: fixed, or per item.
#[derive(Clone)]
pub enum Dynamic {
    /// The same value for every item.
    Fixed(String),
    /// Computed per item (or once for the whole state).
    Using(ItemFn),
}

impl Dynamic {
    /// PHP's `using()`.
    pub fn using(callback: impl Fn(&Item<'_>) -> Option<String> + Send + Sync + 'static) -> Self {
        Self::Using(Arc::new(callback))
    }
}

impl From<&str> for Dynamic {
    fn from(value: &str) -> Self {
        Self::Fixed(value.to_owned())
    }
}

impl From<String> for Dynamic {
    fn from(value: String) -> Self {
        Self::Fixed(value)
    }
}

#[derive(Clone)]
pub(crate) enum StateSource {
    Fixed(Value),
    Using(StateFn),
}

/// The shared options of an entry.
pub struct EntryBase {
    /// `base`.
    pub base: LayoutBase,
    /// `name`.
    pub name: String,
    pub(crate) state: Option<StateSource>,
    /// `default`.
    pub default: Option<Value>,
    /// `url`.
    pub url: Option<Dynamic>,
    /// `openUrlInNewTab`.
    pub open_url_in_new_tab: bool,
    /// `tooltip`.
    pub tooltip: Option<String>,
    /// `helperText`.
    pub helper_text: Option<Content>,
    /// `hint`.
    pub hint: Option<Content>,
    /// `hintIcon`.
    pub hint_icon: Option<String>,
    /// `hintColor`.
    pub hint_color: Option<String>,
    /// `placeholder`.
    pub placeholder: Option<String>,
    /// `extraEntryWrapperAttributes`.
    pub extra_entry_wrapper_attributes: Map<String, Value>,
    /// `alignment`.
    pub alignment: Option<String>,
    /// `slots`.
    pub slots: Vec<(&'static str, Slot, Option<String>)>,
    /// `hintActions`.
    pub hint_actions: Vec<Action>,
    /// `prefixActions`.
    pub prefix_actions: Vec<Action>,
    /// `suffixActions`.
    pub suffix_actions: Vec<Action>,
}

impl EntryBase {
    /// An empty one.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            base: LayoutBase::default(),
            name: name.into(),
            state: None,
            default: None,
            url: None,
            open_url_in_new_tab: false,
            tooltip: None,
            helper_text: None,
            hint: None,
            hint_icon: None,
            hint_color: None,
            placeholder: None,
            extra_entry_wrapper_attributes: Map::new(),
            alignment: None,
            slots: Vec::new(),
            hint_actions: Vec::new(),
            prefix_actions: Vec::new(),
            suffix_actions: Vec::new(),
        }
    }

    /// The entry's state path in its container (`customer.name`, `items.0.name`).
    pub fn state_path(&self, container: &Container) -> String {
        container.absolute_path(&self.name)
    }

    /// The entry's key: the explicit key or its state path.
    pub fn key(&self, container: &Container) -> String {
        self.base.key.clone().unwrap_or_else(|| self.state_path(container))
    }

    /// The label: given, or made from the name (`customer.name` → `Customer`).
    pub fn label(&self) -> String {
        self.base.label.clone().unwrap_or_else(|| crate::support::label_from_name(&self.name, true))
    }

    /// Whether the state is computed (`state()`), not read from the record.
    pub fn has_state_using(&self) -> bool {
        self.state.is_some()
    }

    /// `getState()`: the computed state, the record's attribute (relationships through dots,
    /// lists of related records flattened), or the raw state without a record; the default
    /// when that is empty.
    pub fn raw_state(&self, scope: &Scope, container: &Container) -> Value {
        let state = match &self.state {
            Some(StateSource::Fixed(value)) => value.clone(),
            Some(StateSource::Using(callback)) => callback(scope),
            None => match &scope.record {
                Some(record) => record_state(&Value::Object(record.attributes.clone()), &self.name),
                None => data_get(&Value::Object(scope.state.clone()), &self.state_path(container)),
            },
        };

        if is_blank(&state) { self.default.clone().unwrap_or(state) } else { state }
    }

    /// The entry's URL when it is the same for every item (`url()`), sanitised.
    pub fn url(&self, item: &Item<'_>) -> Option<String> {
        match &self.url {
            Some(Dynamic::Fixed(url)) => html::sanitize_url(url),
            Some(Dynamic::Using(callback)) => callback(item).and_then(|url| html::sanitize_url(&url)),
            None => None,
        }
    }

    /// `Component::toSchema()` with the entry's label, then the class's props, then the
    /// entry's own keys (`name`, `state`, `url`, …).
    pub fn render(&self, spec: &Spec, scope: &Scope, container: &Container, props: Vec<(&str, Value)>, state: Value, url: Value) -> Value {
        let key = self.key(container);
        let mut base_props = props;
        base_props.insert(0, ("label", if self.base.label_hidden { Value::Null } else { json!(self.label()) }));

        let mut schema = self.base.render_with_key(spec, &key, scope, container, base_props);

        let Value::Object(object) = &mut schema else { return schema };

        let inline_label = self.base.inline_label.unwrap_or(container.inline_label);
        let entry: Vec<(&str, Value)> = vec![
            ("name", json!(self.name)),
            ("state", state),
            ("url", url),
            ("openUrlInNewTab", crate::layout::flag(self.open_url_in_new_tab)),
            ("tooltip", json!(self.tooltip)),
            ("helperText", json!(self.helper_text.as_ref().map(Content::escaped))),
            ("hint", json!(self.hint.as_ref().map(Content::escaped))),
            ("hintIcon", json!(self.hint_icon.as_deref().map(crate::icons::resolve))),
            ("hintColor", json!(self.hint_color)),
            ("inlineLabel", crate::layout::flag(inline_label)),
            ("placeholder", if object.contains_key("placeholder") { Value::Null } else { json!(self.placeholder) }),
            ("extraEntryWrapperAttributes", if self.extra_entry_wrapper_attributes.is_empty() { Value::Null } else { Value::Object(self.extra_entry_wrapper_attributes.clone()) }),
            ("alignment", json!(self.alignment)),
            ("slots", self.slots_schema(&key, scope, container)),
            ("prefixActions", self.actions_schema(&self.prefix_actions, scope, container)),
            ("suffixActions", self.actions_schema(&self.suffix_actions, scope, container)),
            ("hintActions", self.actions_schema(&self.hint_actions, scope, container)),
        ];

        for (name, value) in entry {
            if !value.is_null() {
                object.insert(name.to_owned(), value);
            }
        }

        schema
    }

    fn actions_schema(&self, actions: &[Action], scope: &Scope, container: &Container) -> Value {
        let disabled = self.base.is_disabled(scope, container);
        let schemas: Vec<Value> = actions
            .iter()
            .filter(|action| action.is_visible_for(scope.record.as_ref(), scope))
            .map(|action| {
                let mut schema = action.schema_for(scope.record.as_ref(), scope);

                if disabled {
                    schema["disabled"] = json!(true);
                }

                schema
            })
            .collect();

        if schemas.is_empty() { Value::Null } else { Value::Array(schemas) }
    }

    /// `getContentSlotsSchema()`.
    fn slots_schema(&self, key: &str, scope: &Scope, container: &Container) -> Value {
        const ORDER: [&str; 8] = ["aboveLabel", "beforeLabel", "afterLabel", "belowLabel", "aboveContent", "beforeContent", "afterContent", "belowContent"];

        let disabled = self.base.is_disabled(scope, container);
        let inner = self.base.child_container(key, scope, container);
        let mut slots = Map::new();

        for name in ORDER {
            let Some((_, slot, alignment)) = self.slots.iter().find(|(slot, _, _)| *slot == name) else { continue };
            let items = slot.serialize(name, key, scope, &inner, disabled);

            if items.is_empty() {
                continue;
            }

            let alignment = alignment.as_deref().filter(|alignment| ["start", "end", "between"].contains(alignment)).unwrap_or(if name == "afterLabel" { "end" } else { "start" });

            slots.insert(name.to_owned(), json!({ "items": items, "alignment": alignment }));
        }

        if slots.is_empty() { Value::Null } else { Value::Object(slots) }
    }
}

/// `null`, `""` or `[]`.
pub(crate) fn is_blank(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.is_empty(),
        Value::Array(items) => items.is_empty(),
        _ => false,
    }
}

/// `data_get()` for a dotted path through objects and lists.
pub(crate) fn data_get(target: &Value, path: &str) -> Value {
    let mut current = target;

    for segment in path.split('.') {
        current = match current {
            Value::Object(map) => match map.get(segment) {
                Some(value) => value,
                None => return Value::Null,
            },
            Value::Array(items) => match segment.parse::<usize>().ok().and_then(|index| items.get(index)) {
                Some(value) => value,
                None => return Value::Null,
            },
            _ => return Value::Null,
        };
    }

    current.clone()
}

/// A list of related records (objects), as a data source loads a to-many relationship.
fn is_record_list(value: &Value) -> bool {
    matches!(value, Value::Array(items) if items.first().is_some_and(Value::is_object))
}

/// `RecordState::get()`: a dotted path through a record's attributes and loaded relationships;
/// a to-many relationship maps the rest of the path over its records, flattened, without
/// `null`s (`tags.name` → `["php", "rust"]`).
pub(crate) fn record_state(target: &Value, path: &str) -> Value {
    if path.is_empty() {
        return target.clone();
    }

    let segments: Vec<&str> = path.split('.').collect();
    let mut current = target.clone();

    for (index, segment) in segments.iter().enumerate() {
        if current.is_null() {
            return Value::Null;
        }

        if is_record_list(&current) {
            let rest = segments[index..].join(".");
            let mut values = Vec::new();

            for item in current.as_array().into_iter().flatten() {
                flatten_into(record_state(item, &rest), &mut values);
            }

            return Value::Array(values.into_iter().filter(|value| !value.is_null()).collect());
        }

        current = data_get(&current, segment);
    }

    current
}

fn flatten_into(value: Value, out: &mut Vec<Value>) {
    match value {
        Value::Array(items) => items.into_iter().for_each(|item| flatten_into(item, out)),
        Value::Object(map) => map.into_iter().for_each(|(_, item)| flatten_into(item, out)),
        other => out.push(other),
    }
}

/// The items of a relationship list and the related record each comes from
/// (`EvaluatesPerRelatedRecord::getRelatedRecordItems()`), or `None` when the path does not
/// go through a to-many relationship.
pub(crate) fn related_items(record: &Record, name: &str) -> Option<Vec<(Value, Option<Value>)>> {
    if !name.contains('.') {
        return None;
    }

    fn collect(current: &Value, segments: &[&str], owner: Option<&Value>, is_list: &mut bool) -> Vec<(Value, Option<Value>)> {
        let mut current = current.clone();
        let mut owner = owner.cloned();

        for (index, segment) in segments.iter().enumerate() {
            if current.is_null() {
                return Vec::new();
            }

            if is_record_list(&current) {
                *is_list = true;
                let mut items = Vec::new();

                for item in current.as_array().into_iter().flatten() {
                    items.extend(collect(item, &segments[index..], Some(item), is_list));
                }

                return items;
            }

            if current.is_object() && index > 0 {
                owner = Some(current.clone());
            }

            current = data_get(&current, segment);
        }

        match current {
            Value::Array(items) => {
                let mut flat = Vec::new();
                items.into_iter().for_each(|item| flatten_into(item, &mut flat));
                flat.into_iter().filter(|value| !is_blank(value)).map(|value| (value, owner.clone())).collect()
            }
            Value::Null => Vec::new(),
            Value::String(text) if text.is_empty() => Vec::new(),
            other => vec![(other, owner)],
        }
    }

    let mut is_list = false;
    let segments: Vec<&str> = name.split('.').collect();
    let items = collect(&Value::Object(record.attributes.clone()), &segments, None, &mut is_list);

    is_list.then_some(items)
}

/// The builder methods every entry has, on a struct with an `entry: EntryBase`.
#[macro_export]
macro_rules! entry_methods {
    ($type:ty) => {
        impl $type {
            /// PHP's `label()`.
            #[must_use]
            pub fn label(mut self, label: impl Into<String>) -> Self {
                self.entry.base.label = Some(label.into());
                self
            }

            /// PHP's `hiddenLabel()`.
            #[must_use]
            pub fn hidden_label(mut self) -> Self {
                self.entry.base.label_hidden = true;
                self
            }

            /// A key of your own instead of the state path.
            #[must_use]
            pub fn key(mut self, key: impl Into<String>) -> Self {
                self.entry.base.key = Some(key.into());
                self
            }

            /// PHP's `id()`.
            #[must_use]
            pub fn id(mut self, id: impl Into<String>) -> Self {
                self.entry.base.id = Some(id.into());
                self
            }

            /// PHP's `meta()`.
            #[must_use]
            pub fn meta(mut self, meta: serde_json::Value) -> Self {
                if let serde_json::Value::Object(meta) = meta {
                    self.entry.base.meta.extend(meta);
                }
                self
            }

            /// Another renderer type.
            #[must_use]
            pub fn type_name(mut self, kind: impl Into<String>) -> Self {
                self.entry.base.type_override = Some(kind.into());
                self
            }

            /// PHP's `hidden()`.
            #[must_use]
            pub fn hidden(mut self) -> Self {
                self.entry.base.hidden = true.into();
                self
            }

            /// PHP's `hiddenWhen()`.
            #[must_use]
            pub fn hidden_when(mut self, condition: impl Fn(&$crate::Scope) -> bool + Send + Sync + 'static) -> Self {
                self.entry.base.hidden = condition.into();
                self
            }

            /// PHP's `visibleWhen()`.
            #[must_use]
            pub fn visible_when(mut self, condition: impl Fn(&$crate::Scope) -> bool + Send + Sync + 'static) -> Self {
                self.entry.base.hidden = (move |scope: &$crate::Scope| !condition(scope)).into();
                self
            }

            /// PHP's `visibleOn()`.
            #[must_use]
            pub fn visible_on(mut self, operations: impl IntoIterator<Item = $crate::Operation>) -> Self {
                self.entry.base.visible_on = Some(operations.into_iter().collect());
                self
            }

            /// PHP's `hiddenOn()`.
            #[must_use]
            pub fn hidden_on(mut self, operations: impl IntoIterator<Item = $crate::Operation>) -> Self {
                self.entry.base.hidden_on = operations.into_iter().collect();
                self
            }

            /// PHP's `disabled()`.
            #[must_use]
            pub fn disabled(mut self) -> Self {
                self.entry.base.disabled = true.into();
                self
            }

            /// A span (from `lg` up), `"full"`, or spans per breakpoint.
            #[must_use]
            pub fn column_span(mut self, span: impl Into<serde_json::Value>) -> Self {
                self.entry.base.column_span = Some(span.into());
                self
            }

            /// PHP's `columnSpanFull()`.
            #[must_use]
            pub fn column_span_full(self) -> Self {
                self.column_span("full")
            }

            /// PHP's `columnStart()`.
            #[must_use]
            pub fn column_start(mut self, start: impl Into<serde_json::Value>) -> Self {
                self.entry.base.column_start = Some(start.into());
                self
            }

            /// PHP's `columnOrder()`.
            #[must_use]
            pub fn column_order(mut self, order: impl Into<serde_json::Value>) -> Self {
                self.entry.base.column_order = Some(order.into());
                self
            }

            /// PHP's `extraAttributes()`.
            #[must_use]
            pub fn extra_attributes(mut self, attributes: serde_json::Value) -> Self {
                if let serde_json::Value::Object(attributes) = attributes {
                    self.entry.base.extra_attributes = attributes;
                }
                self
            }

            /// The label beside the value (`Some(false)` overrides an inline-label container).
            #[must_use]
            pub fn inline_label(mut self, inline: Option<bool>) -> Self {
                self.entry.base.inline_label = inline;
                self
            }

            /// Sends the operation, the record's key and these record attributes to the frontend.
            #[must_use]
            pub fn expose_context(mut self, record: &[&str], data: Option<serde_json::Value>) -> Self {
                self.entry.base.expose_context = Some((record.iter().map(|attribute| (*attribute).to_owned()).collect(), data));
                self
            }

            /// A fixed state instead of the record's attribute.
            #[must_use]
            pub fn state(mut self, state: impl Into<serde_json::Value>) -> Self {
                self.entry.state = Some($crate::infolists::entry::StateSource::Fixed(state.into()));
                self
            }

            /// The state computed from the scope (record, operation).
            #[must_use]
            pub fn state_using(mut self, state: impl Fn(&$crate::Scope) -> serde_json::Value + Send + Sync + 'static) -> Self {
                self.entry.state = Some($crate::infolists::entry::StateSource::Using(std::sync::Arc::new(state)));
                self
            }

            /// The state when the record's is empty (`null`, `""`, `[]`).
            #[must_use]
            pub fn default(mut self, state: impl Into<serde_json::Value>) -> Self {
                self.entry.default = Some(state.into());
                self
            }

            /// Shown when the state is empty.
            #[must_use]
            pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
                self.entry.placeholder = Some(placeholder.into());
                self
            }

            /// A link (unsafe schemes such as `javascript:` are dropped).
            #[must_use]
            pub fn url(mut self, url: impl Into<$crate::infolists::Dynamic>) -> Self {
                self.entry.url = Some(url.into());
                self
            }

            /// PHP's `openUrlInNewTab()`.
            #[must_use]
            pub fn open_url_in_new_tab(mut self) -> Self {
                self.entry.open_url_in_new_tab = true;
                self
            }

            /// PHP's `tooltip()`.
            #[must_use]
            pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
                self.entry.tooltip = Some(tooltip.into());
                self
            }

            /// Text is escaped; an [`HtmlString`]($crate::html::HtmlString) is sent as markup.
            #[must_use]
            pub fn helper_text(mut self, text: impl Into<$crate::html::Content>) -> Self {
                self.entry.helper_text = Some(text.into());
                self
            }

            /// PHP's `hint()`.
            #[must_use]
            pub fn hint(mut self, hint: impl Into<$crate::html::Content>) -> Self {
                self.entry.hint = Some(hint.into());
                self
            }

            /// PHP's `hintIcon()`.
            #[must_use]
            pub fn hint_icon(mut self, icon: impl Into<String>) -> Self {
                self.entry.hint_icon = Some(icon.into());
                self
            }

            /// PHP's `hintColor()`.
            #[must_use]
            pub fn hint_color(mut self, color: impl Into<String>) -> Self {
                self.entry.hint_color = Some(color.into());
                self
            }

            /// PHP's `hintAction()`.
            #[must_use]
            pub fn hint_action(mut self, action: $crate::actions::Action) -> Self {
                self.entry.hint_actions.push(action);
                self
            }

            /// PHP's `prefixAction()`.
            #[must_use]
            pub fn prefix_action(mut self, action: $crate::actions::Action) -> Self {
                self.entry.prefix_actions.push(action);
                self
            }

            /// PHP's `suffixAction()`.
            #[must_use]
            pub fn suffix_action(mut self, action: $crate::actions::Action) -> Self {
                self.entry.suffix_actions.push(action);
                self
            }

            /// HTML attributes of the entry's wrapper; `merge` adds to the ones set before.
            #[must_use]
            pub fn extra_entry_wrapper_attributes(mut self, attributes: serde_json::Value, merge: bool) -> Self {
                if !merge {
                    self.entry.extra_entry_wrapper_attributes.clear();
                }

                if let serde_json::Value::Object(attributes) = attributes {
                    $crate::html::merge_attributes(&mut self.entry.extra_entry_wrapper_attributes, attributes);
                }
                self
            }

            /// `start`, `center`, `end`, `justify` (`left`/`right` too).
            #[must_use]
            pub fn alignment(mut self, alignment: &str) -> Self {
                self.entry.alignment = Some(match alignment {
                    "left" => "start".into(),
                    "right" => "end".into(),
                    other => other.into(),
                })
                .filter(|alignment: &String| !alignment.is_empty());
                self
            }

            /// PHP's `alignStart()`.
            #[must_use]
            pub fn align_start(self) -> Self {
                self.alignment("start")
            }

            /// PHP's `alignCenter()`.
            #[must_use]
            pub fn align_center(self) -> Self {
                self.alignment("center")
            }

            /// PHP's `alignEnd()`.
            #[must_use]
            pub fn align_end(self) -> Self {
                self.alignment("end")
            }

            /// PHP's `alignJustify()`.
            #[must_use]
            pub fn align_justify(self) -> Self {
                self.alignment("justify")
            }

            /// Content around the label or the value: `slot("aboveLabel", "Text", None)`.
            /// Slots: `aboveLabel`, `beforeLabel`, `afterLabel`, `belowLabel`, `aboveContent`,
            /// `beforeContent`, `afterContent`, `belowContent`; alignment `start`, `end`,
            /// `between`.
            #[must_use]
            pub fn slot(mut self, slot: &'static str, content: impl Into<$crate::layout::Slot>, alignment: Option<&str>) -> Self {
                self.entry.slots.retain(|(name, _, _)| *name != slot);
                self.entry.slots.push((slot, content.into(), alignment.map(str::to_owned)));
                self
            }

            /// PHP's `aboveLabel()`.
            #[must_use]
            pub fn above_label(self, content: impl Into<$crate::layout::Slot>) -> Self {
                self.slot("aboveLabel", content, None)
            }

            /// PHP's `beforeLabel()`.
            #[must_use]
            pub fn before_label(self, content: impl Into<$crate::layout::Slot>) -> Self {
                self.slot("beforeLabel", content, None)
            }

            /// PHP's `afterLabel()`.
            #[must_use]
            pub fn after_label(self, content: impl Into<$crate::layout::Slot>) -> Self {
                self.slot("afterLabel", content, None)
            }

            /// PHP's `belowLabel()`.
            #[must_use]
            pub fn below_label(self, content: impl Into<$crate::layout::Slot>) -> Self {
                self.slot("belowLabel", content, None)
            }

            /// PHP's `aboveContent()`.
            #[must_use]
            pub fn above_content(self, content: impl Into<$crate::layout::Slot>) -> Self {
                self.slot("aboveContent", content, None)
            }

            /// PHP's `beforeContent()`.
            #[must_use]
            pub fn before_content(self, content: impl Into<$crate::layout::Slot>) -> Self {
                self.slot("beforeContent", content, None)
            }

            /// PHP's `afterContent()`.
            #[must_use]
            pub fn after_content(self, content: impl Into<$crate::layout::Slot>) -> Self {
                self.slot("afterContent", content, None)
            }

            /// PHP's `belowContent()`.
            #[must_use]
            pub fn below_content(self, content: impl Into<$crate::layout::Slot>) -> Self {
                self.slot("belowContent", content, None)
            }
        }

        impl $crate::Component for $type {
            fn schema(&self, scope: &$crate::Scope) -> serde_json::Value {
                self.render(scope, &$crate::component::Container::root())
            }

            fn schema_in(&self, scope: &$crate::Scope, container: &$crate::component::Container) -> serde_json::Value {
                self.render(scope, container)
            }

            fn is_visible(&self, scope: &$crate::Scope) -> bool {
                self.entry.base.is_visible(scope)
            }

            fn entry_name(&self) -> Option<&str> {
                Some(&self.entry.name)
            }
        }
    };
}
