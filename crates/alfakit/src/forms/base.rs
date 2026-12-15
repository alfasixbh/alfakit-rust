//! What every field shares (the PHP package's `Field` and `Component` base classes): label,
//! help, hint, required, disabled, read-only, visibility, grid placement, extra attributes,
//! default, `live()`, `afterStateUpdated`, dehydration, extra rules, content slots and field
//! actions. Field types embed a [`FieldBase`] and get its builder methods from
//! [`field_methods!`](crate::field_methods).

use std::sync::Arc;

use laravel::validation::Rule;
use serde_json::{Map, Value, json};

use crate::actions::Action;
use crate::component::Component;
use crate::forms::state::StateUpdate;
use crate::scope::Scope;
use crate::validation::FieldRules;

pub type Condition = Arc<dyn Fn(&Scope) -> bool + Send + Sync>;

/// An `afterStateUpdated` callback: runs on the server when a live field changes, with `$get`
/// / `$set` access to the form state.
pub type StateCallback = Arc<dyn Fn(&mut StateUpdate<'_>) + Send + Sync>;

/// A value transformation (`formatStateUsing`, `dehydrateStateUsing`).
pub type StateMap = Arc<dyn Fn(Value) -> Value + Send + Sync>;

/// `bool` or a condition on the scope (`->required(fn (Get $get) => …)` in PHP).
#[derive(Clone)]
pub enum Flag {
    Fixed(bool),
    When(Condition),
}

impl Flag {
    /// `get`.
    pub fn get(&self, scope: &Scope) -> bool {
        match self {
            Self::Fixed(flag) => *flag,
            Self::When(condition) => condition(scope),
        }
    }
}

impl Default for Flag {
    fn default() -> Self {
        Self::Fixed(false)
    }
}

impl From<bool> for Flag {
    fn from(flag: bool) -> Self {
        Self::Fixed(flag)
    }
}

impl<F: Fn(&Scope) -> bool + Send + Sync + 'static> From<F> for Flag {
    fn from(condition: F) -> Self {
        Self::When(Arc::new(condition))
    }
}

/// A rule added with `rule()` / `named_rule()`, with its Laravel name when it has one.
#[derive(Clone)]
pub struct ExtraRule {
    pub name: Option<String>,
    pub rule: Arc<dyn Fn() -> Rule + Send + Sync>,
}

/// Ends the name of a rule added by `unique()`, so a user's own `named_rule("unique:…", …)` is
/// never taken for one (and rewritten to ignore the edited record). Removed before the name is
/// used as the rule's Laravel name.
const UNIQUE_HELPER: &str = "\u{0}alfakit-unique";

/// The stored name of `unique(table, column)`: `unique:table,column`, marked as the helper's.
#[doc(hidden)]
pub fn unique_rule_name(table: &str, column: &str) -> String {
    format!("unique:{table},{column}{UNIQUE_HELPER}")
}

/// The Laravel name, table and column of a rule added by `unique()`, else `None`.
fn parse_unique_rule_name(name: &str) -> Option<(&str, &str, &str)> {
    let laravel = name.strip_suffix(UNIQUE_HELPER)?;
    let (table, column) = laravel.strip_prefix("unique:")?.split_once(',')?;

    Some((laravel, table, column))
}

/// The rule of `unique(table, column)`, ignoring the row whose `id` is `ignore`.
#[doc(hidden)]
pub fn unique_rule(table: &str, column: &str, ignore: Option<&Value>) -> Rule {
    use laravel::prelude::DatabaseRules;

    let rule = Rule::unique_in::<String>(table, column);

    match ignore {
        Some(Value::Number(number)) if number.as_i64().is_some() => rule.ignore(number.as_i64().unwrap_or_default()).into(),
        Some(Value::String(key)) => rule.ignore(key.clone()).into(),
        Some(other) if !other.is_null() => rule.ignore(crate::tables::support::value_text(other)).into(),
        _ => rule.into(),
    }
}

/// An item of a content slot (`aboveLabel`, `belowContent`, …).
#[derive(Clone)]
pub enum SlotItem {
    /// Plain text (a `Text` component).
    Text(String),
    /// Any schema component (its key is replaced by the slot's).
    Component(Arc<dyn Component>),
}

impl From<&str> for SlotItem {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl From<String> for SlotItem {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

/// The content slots of a field, in the order the PHP package lists them.
pub const SLOT_NAMES: [&str; 10] = ["aboveLabel", "beforeLabel", "afterLabel", "belowLabel", "aboveContent", "beforeContent", "afterContent", "belowContent", "aboveErrorMessage", "belowErrorMessage"];

/// The options every field has.
#[derive(Clone, Default)]
pub struct FieldBase {
    pub name: String,
    /// `statePath()`: where the value lives in the form state (default: the name).
    pub state_path: Option<String>,
    pub id: Option<String>,
    pub label: Option<String>,
    pub hidden_label: bool,
    pub helper_text: Option<String>,
    pub hint: Option<String>,
    pub hint_icon: Option<String>,
    pub hint_color: Option<String>,
    pub placeholder: Option<String>,
    pub inline_label: bool,
    pub required: Flag,
    /// `markAsRequired(false)`: required, without the asterisk.
    pub marked_as_required: Option<bool>,
    pub disabled: Flag,
    pub hidden: Flag,
    pub read_only: Flag,
    pub column_span: Option<Value>,
    pub column_start: Option<Value>,
    pub column_order: Option<Value>,
    pub grow: Option<bool>,
    pub extra_attributes: Map<String, Value>,
    pub meta: Map<String, Value>,
    pub extra_input_attributes: Map<String, Value>,
    pub extra_field_wrapper_attributes: Map<String, Value>,
    pub allow_html_validation_messages: bool,
    pub default: Option<Value>,
    pub live: bool,
    pub live_on_blur: bool,
    pub live_debounce: Option<u64>,
    /// The debounce of `live()` without one: 150 ms for typing, 0 for choices.
    pub default_debounce: u64,
    pub after_state_updated: Vec<StateCallback>,
    pub format_state: Option<StateMap>,
    pub dehydrate_state: Option<StateMap>,
    pub dehydrated: bool,
    pub autofocus: bool,
    pub extra_rules: Vec<ExtraRule>,
    pub slots: Vec<(String, Vec<SlotItem>, String)>,
    pub prefix_actions: Vec<Action>,
    pub suffix_actions: Vec<Action>,
    pub hint_actions: Vec<Action>,
}

impl FieldBase {
    /// Creates it with the defaults.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), dehydrated: true, default_debounce: 150, ..Self::default() }
    }

    /// A field whose changes are choices (selects, toggles): `live()` refreshes at once.
    pub fn choice(name: impl Into<String>) -> Self {
        Self { default_debounce: 0, ..Self::new(name) }
    }

    /// The state path: `statePath()` or the name.
    pub fn path(&self) -> &str {
        self.state_path.as_deref().unwrap_or(&self.name)
    }

    /// The label, or one made from the name: `is_featured` → `Is featured`, `url` → `URL`.
    pub fn label(&self) -> String {
        self.label.clone().unwrap_or_else(|| label_from_name(&self.name))
    }

    /// `live()` or an `afterStateUpdated` callback: changes refresh the form on the server.
    pub fn is_live(&self) -> bool {
        self.live || self.live_on_blur || self.live_debounce.is_some() || !self.after_state_updated.is_empty()
    }

    /// `is disabled`.
    pub fn is_disabled(&self, scope: &Scope) -> bool {
        self.disabled.get(scope)
    }

    /// The keys every field has, as a map to add the type's own to (compatibility wrapper:
    /// prefer [`FieldBase::to_schema`], which keeps PHP's key order).
    pub fn schema(&self, kind: &str, scope: &Scope) -> Map<String, Value> {
        match self.to_schema(kind, scope, Map::new()) {
            Value::Object(object) => object,
            _ => Map::new(),
        }
    }

    /// The field in the schema contract: the component keys, the type's `props`, then the field
    /// keys, as PHP's `Field::toSchema()` orders them. `null`s are left out.
    pub fn to_schema(&self, kind: &str, scope: &Scope, props: Map<String, Value>) -> Value {
        let mut object = Map::new();
        let path = self.path().to_owned();
        let disabled = self.is_disabled(scope);

        object.insert("type".into(), json!(kind));
        object.insert("key".into(), json!(path));
        set(&mut object, "id", self.id.clone());

        if !self.hidden_label {
            object.insert("label".into(), json!(self.label()));
        }

        flag(&mut object, "disabled", disabled);
        set(&mut object, "columnSpan", self.column_span.clone().map(breakpoints));
        set(&mut object, "columnStart", self.column_start.clone().map(breakpoints));
        set(&mut object, "columnOrder", self.column_order.clone().map(breakpoints));
        set(&mut object, "grow", self.grow.filter(|grow| !grow).map(Value::Bool));
        map(&mut object, "extraAttributes", &self.extra_attributes);
        map(&mut object, "meta", &self.meta);

        for (key, value) in props {
            if !value.is_null() {
                object.insert(key, value);
            }
        }

        object.insert("name".into(), json!(self.name));
        object.insert("statePath".into(), json!(path));
        flag(&mut object, "required", self.required.get(scope) && self.marked_as_required.unwrap_or(true));
        flag(&mut object, "readOnly", self.read_only.get(scope));
        flag(&mut object, "autofocus", self.autofocus);
        set(&mut object, "placeholder", self.placeholder.clone());
        set(&mut object, "helperText", self.helper_text.clone());
        set(&mut object, "hint", self.hint.clone());
        set(&mut object, "hintIcon", self.hint_icon.as_deref().map(crate::icons::resolve));
        set(&mut object, "hintColor", self.hint_color.clone());
        flag(&mut object, "inlineLabel", self.inline_label);

        if self.is_live() {
            let debounce = self.live_debounce.or(if self.live_on_blur { None } else { Some(self.default_debounce) });
            object.insert("live".into(), json!({ "onBlur": self.live_on_blur, "debounce": debounce }));
        }

        map(&mut object, "extraInputAttributes", &self.extra_input_attributes);
        map(&mut object, "extraFieldWrapperAttributes", &self.extra_field_wrapper_attributes);
        flag(&mut object, "allowHtmlValidationMessages", self.allow_html_validation_messages);
        set(&mut object, "slots", self.slots_schema(&path, scope));

        for (key, actions) in [("prefixActions", &self.prefix_actions), ("suffixActions", &self.suffix_actions), ("hintActions", &self.hint_actions)] {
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

            if !schemas.is_empty() {
                object.insert(key.into(), Value::Array(schemas));
            }
        }

        Value::Object(object)
    }

    fn slots_schema(&self, path: &str, scope: &Scope) -> Option<Value> {
        let mut slots = Map::new();

        for name in SLOT_NAMES {
            let Some((_, items, alignment)) = self.slots.iter().find(|(slot, _, _)| slot == name) else { continue };
            let items: Vec<Value> = items
                .iter()
                .enumerate()
                .filter_map(|(index, item)| {
                    let key = format!("{path}::{name}.{index}");
                    let component = match item {
                        SlotItem::Text(text) => json!({ "type": "Text", "key": key, "content": text }),
                        SlotItem::Component(component) => {
                            if !component.is_visible(scope) {
                                return None;
                            }
                            let mut schema = component.schema(scope);
                            schema["key"] = json!(key);
                            schema
                        }
                    };

                    Some(json!({ "component": component }))
                })
                .collect();

            if !items.is_empty() {
                slots.insert(name.into(), json!({ "items": items, "alignment": alignment }));
            }
        }

        (!slots.is_empty()).then_some(Value::Object(slots))
    }

    /// `required` / `nullable` and the extra rules.
    pub fn rules(&self, scope: &Scope) -> FieldRules {
        self.rules_with(scope, |_| {})
    }

    /// The field's rules: `required` / `nullable`, the type's rules (added by `types`), then the
    /// extra rules, as PHP's `getValidationRules()` orders them.
    pub fn rules_with(&self, scope: &Scope, types: impl FnOnce(&mut FieldRules)) -> FieldRules {
        let mut rules = FieldRules { label: Some(self.label()), nullable: true, required: self.required.get(scope), ..FieldRules::default() };

        types(&mut rules);

        for extra in &self.extra_rules {
            match &extra.name {
                // `unique()` ignores the record of an edit page's form.
                Some(name) if let Some((laravel, table, column)) = parse_unique_rule_name(name) => {
                    let ignore = scope.record.as_ref().filter(|_| scope.operation == Some(crate::scope::Operation::Edit)).map(|record| &record.key);
                    rules.add(laravel.to_owned(), unique_rule(table, column, ignore));
                }
                Some(name) => {
                    rules.add(name.clone(), (extra.rule)());
                }
                None => {
                    rules.push((extra.rule)());
                }
            }
        }

        rules
    }

    /// The state of a new record: the default, or `empty`.
    pub fn default_or(&self, empty: Value) -> Value {
        self.default.clone().unwrap_or(empty)
    }

    /// Applies `formatStateUsing` to a hydrated value.
    pub fn format(&self, value: Value) -> Value {
        match &self.format_state {
            Some(format) => format(value),
            None => value,
        }
    }

    /// `dehydrated(false)` gives `None`; otherwise `dehydrateStateUsing` or the value.
    pub fn finish(&self, value: Value) -> Option<Value> {
        if !self.dehydrated {
            return None;
        }

        Some(match &self.dehydrate_state {
            Some(dehydrate) => dehydrate(value),
            None => value,
        })
    }

    /// Runs the `afterStateUpdated` callbacks.
    pub fn call_after_state_updated(&self, update: &mut StateUpdate<'_>) {
        for callback in &self.after_state_updated {
            callback(update);
        }
    }
}

/// Inserts `value` unless it is `None` / `null` (PHP's `Serializable::compact`).
pub fn set(object: &mut Map<String, Value>, key: &str, value: Option<impl Into<Value>>) {
    if let Some(value) = value {
        let value = value.into();

        if !value.is_null() {
            object.insert(key.to_owned(), value);
        }
    }
}

/// Inserts `true` for a set flag (PHP's `$flag ?: null`).
pub fn flag(object: &mut Map<String, Value>, key: &str, value: bool) {
    if value {
        object.insert(key.to_owned(), Value::Bool(true));
    }
}

/// Inserts a non-empty map (PHP's `$array ?: null`).
pub fn map(object: &mut Map<String, Value>, key: &str, value: &Map<String, Value>) {
    if !value.is_empty() {
        object.insert(key.to_owned(), Value::Object(value.clone()));
    }
}

/// Props in order, `null`s kept for [`FieldBase::to_schema`] to drop:
/// `props![("min", min), ("step", step)]`.
#[macro_export]
macro_rules! props {
    ($(($key:expr, $value:expr)),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut props = serde_json::Map::new();
        $(props.insert($key.to_string(), serde_json::to_value($value).unwrap_or(serde_json::Value::Null));)*
        props
    }};
}

/// A number from an `f64`, written as an integer when whole (PHP's `json_encode` of `1.0`).
pub fn number(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() < 9.0e15 { json!(value as i64) } else { json!(value) }
}

/// `true` as `true`, `false` as `null` (PHP's `$flag ?: null`).
pub fn truthy(value: bool) -> Value {
    if value { Value::Bool(true) } else { Value::Null }
}

/// The grid columns of a component with children: `None` → one column, two from `lg`; a
/// number `n` → one column, `n` from `lg`; a map as given.
pub fn columns(columns: Option<Value>) -> Value {
    match columns {
        None | Some(Value::Null) => json!({ "default": 1, "lg": 2 }),
        Some(Value::Object(map)) => Value::Object(map),
        Some(other) => json!({ "default": 1, "lg": other }),
    }
}

/// Grid placement per breakpoint, as PHP normalises it: a number applies from `lg` up,
/// `"full"` at every size, a map as given.
pub fn breakpoints(value: Value) -> Value {
    match value {
        Value::Object(_) | Value::Null => value,
        Value::String(text) if text == "full" => json!({ "default": "full" }),
        other => json!({ "lg": other }),
    }
}

/// The label of a field from its name (PHP's `Labels::fromName` for fields): the last segment,
/// without an `_id` suffix, in words, acronyms upper-cased: `author_id` → `Author`,
/// `seo_title` → `SEO title`.
pub fn label_from_name(name: &str) -> String {
    crate::support::label_from_name(name, false)
}

/// The builder methods every field type has, on a struct with a `base: FieldBase`.
#[macro_export]
macro_rules! field_methods {
    ($type:ty) => {
        impl $type {
            /// Sets `label` (label).
            #[must_use]
            pub fn label(mut self, label: impl Into<String>) -> Self {
                self.base.label = Some(label.into());
                self
            }

            /// Hides the label (`hiddenLabel()`).
            #[must_use]
            pub fn hidden_label(mut self) -> Self {
                self.base.hidden_label = true;
                self
            }

            /// `statePath()`: where the value lives in the form state (default: the name).
            #[must_use]
            pub fn state_path(mut self, path: impl Into<String>) -> Self {
                self.base.state_path = Some(path.into());
                self
            }

            /// Sets `id` (id).
            #[must_use]
            pub fn id(mut self, id: impl Into<String>) -> Self {
                self.base.id = Some(id.into());
                self
            }

            /// Sets `helper_text` (helper text).
            #[must_use]
            pub fn helper_text(mut self, text: impl Into<String>) -> Self {
                self.base.helper_text = Some(text.into());
                self
            }

            /// Sets `hint` (hint).
            #[must_use]
            pub fn hint(mut self, text: impl Into<String>) -> Self {
                self.base.hint = Some(text.into());
                self
            }

            /// A Lucide name, `heroicon-o-*` name or alias.
            #[must_use]
            pub fn hint_icon(mut self, icon: impl Into<String>) -> Self {
                self.base.hint_icon = Some(icon.into());
                self
            }

            /// Sets `hint_color` (hint color).
            #[must_use]
            pub fn hint_color(mut self, color: impl Into<String>) -> Self {
                self.base.hint_color = Some(color.into());
                self
            }

            /// Sets `placeholder` (placeholder).
            #[must_use]
            pub fn placeholder(mut self, text: impl Into<String>) -> Self {
                self.base.placeholder = Some(text.into());
                self
            }

            /// Sets `inline_label` (inline label).
            #[must_use]
            pub fn inline_label(mut self) -> Self {
                self.base.inline_label = true;
                self
            }

            /// `required()` or `required_when(|scope| …)`.
            #[must_use]
            pub fn required(mut self) -> Self {
                self.base.required = true.into();
                self
            }

            /// Sets `required_when` (required when).
            #[must_use]
            pub fn required_when(mut self, condition: impl Fn(&$crate::Scope) -> bool + Send + Sync + 'static) -> Self {
                self.base.required = condition.into();
                self
            }

            /// `markAsRequired(false)`: keeps the rule, hides the asterisk.
            #[must_use]
            pub fn mark_as_required(mut self, marked: bool) -> Self {
                self.base.marked_as_required = Some(marked);
                self
            }

            /// Disabled fields are neither validated nor saved.
            #[must_use]
            pub fn disabled(mut self) -> Self {
                self.base.disabled = true.into();
                self
            }

            /// Sets `disabled_when` (disabled when).
            #[must_use]
            pub fn disabled_when(mut self, condition: impl Fn(&$crate::Scope) -> bool + Send + Sync + 'static) -> Self {
                self.base.disabled = condition.into();
                self
            }

            /// `disabledOn('edit')`.
            #[must_use]
            pub fn disabled_on(self, operation: $crate::Operation) -> Self {
                self.disabled_when(move |scope| scope.operation == Some(operation))
            }

            /// The browser can't change the value: the saved value is the record's (or the default).
            #[must_use]
            pub fn read_only(mut self) -> Self {
                self.base.read_only = true.into();
                self
            }

            /// Sets `read_only_when` (read only when).
            #[must_use]
            pub fn read_only_when(mut self, condition: impl Fn(&$crate::Scope) -> bool + Send + Sync + 'static) -> Self {
                self.base.read_only = condition.into();
                self
            }

            /// Sets `hidden` (hidden).
            #[must_use]
            pub fn hidden(mut self) -> Self {
                self.base.hidden = true.into();
                self
            }

            /// Sets `hidden_when` (hidden when).
            #[must_use]
            pub fn hidden_when(mut self, condition: impl Fn(&$crate::Scope) -> bool + Send + Sync + 'static) -> Self {
                self.base.hidden = condition.into();
                self
            }

            /// Sets `visible_when` (visible when).
            #[must_use]
            pub fn visible_when(mut self, condition: impl Fn(&$crate::Scope) -> bool + Send + Sync + 'static) -> Self {
                self.base.hidden = (move |scope: &$crate::Scope| !condition(scope)).into();
                self
            }

            /// `visibleOn('edit')`.
            #[must_use]
            pub fn visible_on(self, operation: $crate::Operation) -> Self {
                self.visible_when(move |scope| scope.operation == Some(operation))
            }

            /// `hiddenOn('create')`.
            #[must_use]
            pub fn hidden_on(self, operation: $crate::Operation) -> Self {
                self.hidden_when(move |scope| scope.operation == Some(operation))
            }

            /// A span (`2` from `lg` up, `"full"`) or spans per breakpoint
            /// (`json!({"default": 1, "lg": 2})`).
            #[must_use]
            pub fn column_span(mut self, span: impl Into<serde_json::Value>) -> Self {
                self.base.column_span = Some(span.into());
                self
            }

            /// Sets `column_span_full` (column span full).
            #[must_use]
            pub fn column_span_full(self) -> Self {
                self.column_span("full")
            }

            /// Sets `column_start` (column start).
            #[must_use]
            pub fn column_start(mut self, start: impl Into<serde_json::Value>) -> Self {
                self.base.column_start = Some(start.into());
                self
            }

            /// Sets `column_order` (column order).
            #[must_use]
            pub fn column_order(mut self, order: impl Into<serde_json::Value>) -> Self {
                self.base.column_order = Some(order.into());
                self
            }

            /// Sets `grow` (grow).
            #[must_use]
            pub fn grow(mut self, grow: bool) -> Self {
                self.base.grow = Some(grow);
                self
            }

            /// Attributes of the field's wrapper element (`class` is merged by the renderer).
            #[must_use]
            pub fn extra_attributes(mut self, attributes: serde_json::Value) -> Self {
                if let serde_json::Value::Object(attributes) = attributes {
                    $crate::html::merge_attributes(&mut self.base.extra_attributes, attributes);
                }
                self
            }

            /// Sets `meta` (meta).
            #[must_use]
            pub fn meta(mut self, meta: serde_json::Value) -> Self {
                if let serde_json::Value::Object(meta) = meta {
                    self.base.meta.extend(meta);
                }
                self
            }

            /// Attributes of the input element.
            #[must_use]
            pub fn extra_input_attributes(mut self, attributes: serde_json::Value) -> Self {
                if let serde_json::Value::Object(attributes) = attributes {
                    $crate::html::merge_attributes(&mut self.base.extra_input_attributes, attributes);
                }
                self
            }

            /// Sets `extra_field_wrapper_attributes` (extra field wrapper attributes).
            #[must_use]
            pub fn extra_field_wrapper_attributes(mut self, attributes: serde_json::Value) -> Self {
                if let serde_json::Value::Object(attributes) = attributes {
                    $crate::html::merge_attributes(&mut self.base.extra_field_wrapper_attributes, attributes);
                }
                self
            }

            /// Sets `allow_html_validation_messages` (allow html validation messages).
            #[must_use]
            pub fn allow_html_validation_messages(mut self) -> Self {
                self.base.allow_html_validation_messages = true;
                self
            }

            /// The value of a new record's form.
            #[must_use]
            pub fn default(mut self, value: impl Into<serde_json::Value>) -> Self {
                self.base.default = Some(value.into());
                self
            }

            /// Changes refresh the form on the server.
            #[must_use]
            pub fn live(mut self) -> Self {
                self.base.live = true;
                self
            }

            /// Refreshes when the field loses focus.
            #[must_use]
            pub fn live_on_blur(mut self) -> Self {
                self.base.live = true;
                self.base.live_on_blur = true;
                self
            }

            /// Refreshes `milliseconds` after the last change.
            #[must_use]
            pub fn live_debounce(mut self, milliseconds: u64) -> Self {
                self.base.live = true;
                self.base.live_debounce = Some(milliseconds);
                self
            }

            /// Runs on the server when the value changes (makes the field live):
            /// `.after_state_updated(|update| { let title = update.value(); update.set("slug", …); })`.
            #[must_use]
            pub fn after_state_updated(mut self, callback: impl Fn(&mut $crate::forms::StateUpdate<'_>) + Send + Sync + 'static) -> Self {
                self.base.after_state_updated.push(std::sync::Arc::new(callback));
                self
            }

            /// Changes the value read from the record before the form shows it.
            #[must_use]
            pub fn format_state_using(mut self, format: impl Fn(serde_json::Value) -> serde_json::Value + Send + Sync + 'static) -> Self {
                self.base.format_state = Some(std::sync::Arc::new(format));
                self
            }

            /// Changes the value before it is saved.
            #[must_use]
            pub fn dehydrate_state_using(mut self, dehydrate: impl Fn(serde_json::Value) -> serde_json::Value + Send + Sync + 'static) -> Self {
                self.base.dehydrate_state = Some(std::sync::Arc::new(dehydrate));
                self
            }

            /// `dehydrated(false)` leaves the value out of what is saved (it is still validated).
            #[must_use]
            pub fn dehydrated(mut self, dehydrated: bool) -> Self {
                self.base.dehydrated = dehydrated;
                self
            }

            /// Sets `autofocus` (autofocus).
            #[must_use]
            pub fn autofocus(mut self) -> Self {
                self.base.autofocus = true;
                self
            }

            /// A validation rule beyond the field's own, e.g. `|| Rule::email()`.
            #[must_use]
            pub fn rule(mut self, rule: impl Fn() -> laravel::validation::Rule + Send + Sync + 'static) -> Self {
                self.base.extra_rules.push($crate::forms::ExtraRule { name: None, rule: std::sync::Arc::new(rule) });
                self
            }

            /// The value must not be in `column` of another row of `table` (`unique:table,column`,
            /// compared as text). On an edit page (the scope's operation is `Edit`) the record
            /// being edited is ignored, by its `id`, as PHP's `unique(ignoreRecord: true)`.
            /// Action modals (a table row's or a relation manager's Edit modal) build their form
            /// in the page's scope, so there no record is ignored. For another key column, a
            /// typed value or extra conditions, use `named_rule("unique", …)` with
            /// `Rule::unique_in` yourself.
            #[must_use]
            pub fn unique(self, table: impl Into<String>, column: impl Into<String>) -> Self {
                let (table, column) = (table.into(), column.into());
                let name = $crate::forms::unique_rule_name(&table, &column);

                self.named_rule(name, move || $crate::forms::unique_rule(&table, &column, None))
            }

            /// A validation rule with its Laravel name (`"alpha"`, `"max:10"`), listed in the
            /// field's `FieldRules::laravel()`.
            #[must_use]
            pub fn named_rule(mut self, name: impl Into<String>, rule: impl Fn() -> laravel::validation::Rule + Send + Sync + 'static) -> Self {
                self.base.extra_rules.push($crate::forms::ExtraRule { name: Some(name.into()), rule: std::sync::Arc::new(rule) });
                self
            }

            /// Content in one of the field's slots (`"aboveLabel"`, `"belowContent"`, …), aligned
            /// `"start"`, `"center"` or `"end"`.
            #[must_use]
            pub fn slot(mut self, slot: &str, items: Vec<$crate::forms::SlotItem>, alignment: &str) -> Self {
                self.base.slots.retain(|(name, _, _)| name != slot);
                self.base.slots.push((slot.to_owned(), items, alignment.to_owned()));
                self
            }

            /// Sets `above_label` (above label).
            #[must_use]
            pub fn above_label(self, text: impl Into<$crate::forms::SlotItem>) -> Self {
                self.slot("aboveLabel", vec![text.into()], "start")
            }

            /// Sets `below_label` (below label).
            #[must_use]
            pub fn below_label(self, text: impl Into<$crate::forms::SlotItem>) -> Self {
                self.slot("belowLabel", vec![text.into()], "start")
            }

            /// Sets `above_content` (above content).
            #[must_use]
            pub fn above_content(self, text: impl Into<$crate::forms::SlotItem>) -> Self {
                self.slot("aboveContent", vec![text.into()], "start")
            }

            /// Sets `below_content` (below content).
            #[must_use]
            pub fn below_content(self, text: impl Into<$crate::forms::SlotItem>) -> Self {
                self.slot("belowContent", vec![text.into()], "start")
            }

            /// An action button before the input.
            #[must_use]
            pub fn prefix_action(mut self, action: $crate::actions::Action) -> Self {
                self.base.prefix_actions.push(action);
                self
            }

            /// An action button after the input.
            #[must_use]
            pub fn suffix_action(mut self, action: $crate::actions::Action) -> Self {
                self.base.suffix_actions.push(action);
                self
            }

            /// An action next to the hint.
            #[must_use]
            pub fn hint_action(mut self, action: $crate::actions::Action) -> Self {
                self.base.hint_actions.push(action);
                self
            }

            /// The field's shared options.
            pub fn base(&self) -> &$crate::forms::FieldBase {
                &self.base
            }
        }
    };
}

/// Implements `Component` for a field type with a `to_schema(&self, &Scope) -> Value` method.
#[macro_export]
macro_rules! field_component {
    ($type:ty) => {
        impl $crate::Component for $type {
            fn schema(&self, scope: &$crate::Scope) -> serde_json::Value {
                self.to_schema(scope)
            }

            fn as_field(&self) -> Option<&dyn $crate::Field> {
                Some(self)
            }

            fn is_visible(&self, scope: &$crate::Scope) -> bool {
                !self.base.hidden.get(scope)
            }
        }
    };
}

/// The `Field` methods every type shares; use inside `impl Field for …`.
#[macro_export]
macro_rules! field_common {
    () => {
        $crate::field_common!(without_updates);

        fn after_state_updated(&self, update: &mut $crate::forms::StateUpdate<'_>) {
            self.base.call_after_state_updated(update);
        }
    };
    (without_updates) => {
        fn state_path(&self) -> &str {
            self.base.path()
        }

        fn is_live(&self) -> bool {
            self.base.is_live()
        }

        fn is_disabled(&self, scope: &$crate::Scope) -> bool {
            self.base.is_disabled(scope)
        }

        fn is_read_only(&self, scope: &$crate::Scope) -> bool {
            self.base.read_only.get(scope)
        }
    };
}
