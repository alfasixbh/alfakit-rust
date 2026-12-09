//! What every schema component shares (PHP's `Schemas\Components\Component`): key, id, label,
//! visibility, disabled, columns and spans, grow, extra attributes, meta, dense/gap, inline
//! labels, `exposeContext()` and child components. Layout and prime components embed a
//! [`LayoutBase`] and get its builder methods from [`layout_methods!`](crate::layout_methods).

use serde_json::{Map, Value, json};

use crate::component::{self, Component, Container};
use crate::forms::Flag;
use crate::scope::{Operation, Scope};

/// The shared options of a schema component.
#[derive(Default)]
pub struct LayoutBase {
    /// `key`.
    pub key: Option<String>,
    /// `id`.
    pub id: Option<String>,
    /// `label`.
    pub label: Option<String>,
    /// `labelHidden`.
    pub label_hidden: bool,
    /// `typeOverride`.
    pub type_override: Option<String>,
    /// `disabled`.
    pub disabled: Flag,
    /// `disabledOn`.
    pub disabled_on: Vec<Operation>,
    /// `hidden`.
    pub hidden: Flag,
    /// `visibleOn`.
    pub visible_on: Option<Vec<Operation>>,
    /// `hiddenOn`.
    pub hidden_on: Vec<Operation>,
    /// `columns`.
    pub columns: Option<Value>,
    /// `columnSpan`.
    pub column_span: Option<Value>,
    /// `columnStart`.
    pub column_start: Option<Value>,
    /// `columnOrder`.
    pub column_order: Option<Value>,
    /// `grow`.
    pub grow: Option<bool>,
    /// `extraAttributes`.
    pub extra_attributes: Map<String, Value>,
    /// `meta`.
    pub meta: Map<String, Value>,
    /// `dense`.
    pub dense: bool,
    /// `noGap`.
    pub no_gap: bool,
    /// `inlineLabel`.
    pub inline_label: Option<bool>,
    /// `exposeContext`.
    pub expose_context: Option<(Vec<String>, Option<Value>)>,
    /// `components`.
    pub components: Vec<Box<dyn Component>>,
    /// `statePath()` (or a `relationship()` name): children nest their state under it.
    pub state_path: Option<String>,
    /// `deferLoading()`: the PHP package sends the children in a follow-up request on the first
    /// page render. Not ported: the children are always sent (as PHP does outside that render).
    pub defer_loading: bool,
    /// `rootHeadingLevel()`: the heading level of the sections directly inside.
    pub root_heading_level: Option<u8>,
}

/// How a component class renders its base keys.
pub struct Spec {
    /// The `type` sent to the renderer.
    pub kind: &'static str,
    /// The kebab-cased class name generated keys are made of (`section` → `section-0`).
    pub kebab: &'static str,
    /// `columns` when none are set (`getDefaultColumns()` or the class's `setUp()`).
    pub default_columns: Value,
}

impl LayoutBase {
    /// A base with the label hidden (most layout classes call `hiddenLabel()` in `setUp()`).
    pub fn hidden_label() -> Self {
        Self { label_hidden: true, ..Self::default() }
    }

    /// Whether the component is rendered for the scope.
    pub fn is_visible(&self, scope: &Scope) -> bool {
        if self.hidden.get(scope) {
            return false;
        }

        let operation = scope.operation;

        if let Some(visible_on) = &self.visible_on
            && !operation.is_some_and(|operation| visible_on.contains(&operation))
        {
            return false;
        }

        !operation.is_some_and(|operation| self.hidden_on.contains(&operation))
    }

    /// Whether the component (or its parent) is disabled.
    pub fn is_disabled(&self, scope: &Scope, container: &Container) -> bool {
        self.disabled.get(scope) || scope.operation.is_some_and(|operation| self.disabled_on.contains(&operation)) || container.disabled
    }

    /// The absolute state path the children nest under, when the component has its own.
    pub fn own_state_path(&self, container: &Container) -> Option<String> {
        self.state_path.as_deref().map(|path| container.absolute_path(path))
    }

    /// `getKey()`: the explicit key, the component's own state path, or one generated from
    /// its place in the tree.
    pub fn key(&self, kebab: &str, container: &Container) -> String {
        if let Some(key) = &self.key {
            return key.clone();
        }

        if let Some(path) = self.own_state_path(container) {
            return path;
        }

        container.generated_key(kebab)
    }

    /// `getColumns()`: a number applies from `lg` up.
    pub fn columns(&self, default: &Value) -> Value {
        match &self.columns {
            None => default.clone(),
            Some(Value::Number(number)) => json!({ "default": 1, "lg": number }),
            Some(columns) => columns.clone(),
        }
    }

    /// The container the children are rendered in.
    pub fn child_container(&self, key: &str, scope: &Scope, container: &Container) -> Container {
        let mut child = container.child(key, self.own_state_path(container), self.is_disabled(scope, container), self.inline_label.unwrap_or(container.inline_label));

        if let Some(level) = self.root_heading_level {
            child.section_level = level.clamp(1, 6);
        }

        child
    }

    /// The children's schemas.
    pub fn children(&self, key: &str, scope: &Scope, container: &Container) -> Vec<Value> {
        component::schemas_in(&self.components, scope, &self.child_container(key, scope, container))
    }

    /// `Component::toSchema()`: the base keys, the children, then the class's own `props`
    /// (a prop that is also a base key replaces it in place, as PHP's array spread does), with
    /// `null`s left out.
    pub fn render(&self, spec: &Spec, scope: &Scope, container: &Container, props: Vec<(&str, Value)>) -> Value {
        let key = self.key(spec.kebab, container);
        self.render_with_key(spec, &key, scope, container, props)
    }

    /// [`render`](Self::render) with a key the class computed already.
    pub fn render_with_key(&self, spec: &Spec, key: &str, scope: &Scope, container: &Container, props: Vec<(&str, Value)>) -> Value {
        let has_children = !self.components.is_empty();
        let mut object = Map::new();

        object.insert("type".into(), json!(self.type_override.as_deref().unwrap_or(spec.kind)));
        object.insert("key".into(), json!(key));
        object.insert("id".into(), json!(self.id));
        object.insert("label".into(), if self.label_hidden { Value::Null } else { json!(self.label) });
        object.insert("disabled".into(), if self.is_disabled(scope, container) { json!(true) } else { Value::Null });
        object.insert("columns".into(), if has_children { self.columns(&spec.default_columns) } else { Value::Null });
        object.insert("columnSpan".into(), normalize_breakpoints(self.column_span.as_ref()));
        object.insert("columnStart".into(), normalize_breakpoints(self.column_start.as_ref()));
        object.insert(
            "columnOrder".into(),
            match &self.column_order {
                Some(Value::Number(order)) => json!({ "default": order }),
                Some(order) => order.clone(),
                None => Value::Null,
            },
        );
        object.insert("grow".into(), if self.grow == Some(false) { json!(false) } else { Value::Null });
        object.insert("extraAttributes".into(), if self.extra_attributes.is_empty() { Value::Null } else { Value::Object(self.extra_attributes.clone()) });
        object.insert("meta".into(), if self.meta.is_empty() { Value::Null } else { Value::Object(self.meta.clone()) });

        if has_children {
            // A class that sends its own `schema` (RepeatableEntry renders its children per
            // item) replaces the children: they aren't rendered here, where their callbacks
            // would run with the owner's record (PHP's `serializesChildSchema()`).
            let own_schema = props.iter().any(|(name, _)| *name == "schema");
            object.insert("schema".into(), if own_schema { Value::Null } else { Value::Array(self.children(key, scope, container)) });
            object.insert("dense".into(), if self.dense { json!(true) } else { Value::Null });
            object.insert("gap".into(), if self.no_gap { json!(false) } else { Value::Null });
        }

        object.insert("context".into(), self.context(scope, container));

        merge_props(&mut object, props);

        Value::Object(object)
    }

    /// `getFrontendContext()` for `exposeContext()`.
    fn context(&self, scope: &Scope, container: &Container) -> Value {
        let Some((attributes, data)) = &self.expose_context else {
            return Value::Null;
        };

        let record = scope.record.as_ref().filter(|_| !attributes.is_empty()).map(|record| {
            let mut values = Map::new();

            for attribute in attributes {
                data_set(&mut values, attribute, record.get(attribute).cloned().unwrap_or(Value::Null));
            }

            Value::Object(values)
        });

        json!({
            "operation": scope.operation.map(Operation::as_str),
            "recordKey": scope.record.as_ref().map(|record| record.key.clone()),
            "record": record,
            "data": data.clone().filter(|data| !is_empty(data)),
            "basePath": container.state_path,
        })
    }
}

/// Adds a class's props to the base keys: an existing key keeps its place, `null`s go.
pub(crate) fn merge_props(object: &mut Map<String, Value>, props: Vec<(&str, Value)>) {
    for (key, value) in props {
        object.insert(key.to_owned(), value);
    }

    object.retain(|_, value| !value.is_null());
}

/// `normalizeBreakpoints()`: a number applies from `lg` up, `"full"` everywhere.
pub(crate) fn normalize_breakpoints(value: Option<&Value>) -> Value {
    match value {
        None | Some(Value::Null) => Value::Null,
        Some(Value::Object(map)) => Value::Object(map.clone()),
        Some(Value::String(full)) if full == "full" => json!({ "default": "full" }),
        Some(other) => json!({ "lg": other }),
    }
}

/// `data_set()` for a dotted path.
pub(crate) fn data_set(target: &mut Map<String, Value>, path: &str, value: Value) {
    let mut parts = path.splitn(2, '.');
    let first = parts.next().unwrap_or_default().to_owned();

    match parts.next() {
        None => {
            target.insert(first, value);
        }
        Some(rest) => {
            let entry = target.entry(first).or_insert_with(|| Value::Object(Map::new()));

            if !entry.is_object() {
                *entry = Value::Object(Map::new());
            }

            if let Value::Object(map) = entry {
                data_set(map, rest, value);
            }
        }
    }
}

/// PHP's "empty" for `?:`: `null`, `false`, `0`, `""`, `[]`.
pub(crate) fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Bool(flag) => !flag,
        Value::String(text) => text.is_empty() || text == "0",
        Value::Array(items) => items.is_empty(),
        Value::Object(map) => map.is_empty(),
        Value::Number(number) => number.as_f64() == Some(0.0),
    }
}

/// `true` as `true`, anything else as `null` (PHP's `$flag ?: null`).
pub(crate) fn flag(value: bool) -> Value {
    if value { Value::Bool(true) } else { Value::Null }
}

/// The builder methods every schema component has, on a struct with a `base: LayoutBase`.
#[macro_export]
macro_rules! layout_methods {
    ($type:ty) => {
        impl $type {
            /// A key of your own instead of the generated one.
            #[must_use]
            pub fn key(mut self, key: impl Into<String>) -> Self {
                self.base.key = Some(key.into());
                self
            }

            /// The HTML `id`.
            #[must_use]
            pub fn id(mut self, id: impl Into<String>) -> Self {
                self.base.id = Some(id.into());
                self
            }

            /// PHP's `label()`.
            #[must_use]
            pub fn label(mut self, label: impl Into<String>) -> Self {
                self.base.label = Some(label.into());
                self
            }

            /// PHP's `hiddenLabel()`.
            #[must_use]
            pub fn hidden_label(mut self) -> Self {
                self.base.label_hidden = true;
                self
            }

            /// Another renderer type (a component registered in the frontend's registry).
            #[must_use]
            pub fn type_name(mut self, kind: impl Into<String>) -> Self {
                self.base.type_override = Some(kind.into());
                self
            }

            /// PHP's `disabled()`.
            #[must_use]
            pub fn disabled(mut self) -> Self {
                self.base.disabled = true.into();
                self
            }

            /// PHP's `disabledWhen()`.
            #[must_use]
            pub fn disabled_when(mut self, condition: impl Fn(&$crate::Scope) -> bool + Send + Sync + 'static) -> Self {
                self.base.disabled = condition.into();
                self
            }

            /// PHP's `disabledOn()`.
            #[must_use]
            pub fn disabled_on(mut self, operations: impl IntoIterator<Item = $crate::Operation>) -> Self {
                self.base.disabled_on = operations.into_iter().collect();
                self
            }

            /// PHP's `hidden()`.
            #[must_use]
            pub fn hidden(mut self) -> Self {
                self.base.hidden = true.into();
                self
            }

            /// PHP's `hiddenWhen()`.
            #[must_use]
            pub fn hidden_when(mut self, condition: impl Fn(&$crate::Scope) -> bool + Send + Sync + 'static) -> Self {
                self.base.hidden = condition.into();
                self
            }

            /// PHP's `visibleWhen()`.
            #[must_use]
            pub fn visible_when(mut self, condition: impl Fn(&$crate::Scope) -> bool + Send + Sync + 'static) -> Self {
                self.base.hidden = (move |scope: &$crate::Scope| !condition(scope)).into();
                self
            }

            /// Shown only for these operations.
            #[must_use]
            pub fn visible_on(mut self, operations: impl IntoIterator<Item = $crate::Operation>) -> Self {
                self.base.visible_on = Some(operations.into_iter().collect());
                self
            }

            /// PHP's `hiddenOn()`.
            #[must_use]
            pub fn hidden_on(mut self, operations: impl IntoIterator<Item = $crate::Operation>) -> Self {
                self.base.hidden_on = operations.into_iter().collect();
                self
            }

            /// A number of columns (from `lg` up) or columns per breakpoint
            /// (`json!({"default": 1, "md": 2})`).
            #[must_use]
            pub fn columns(mut self, columns: impl Into<serde_json::Value>) -> Self {
                self.base.columns = Some(columns.into());
                self
            }

            /// A span (from `lg` up), `"full"`, or spans per breakpoint.
            #[must_use]
            pub fn column_span(mut self, span: impl Into<serde_json::Value>) -> Self {
                self.base.column_span = Some(span.into());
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
                self.base.column_start = Some(start.into());
                self
            }

            /// The visual order in the grid (a number applies at every size).
            #[must_use]
            pub fn column_order(mut self, order: impl Into<serde_json::Value>) -> Self {
                self.base.column_order = Some(order.into());
                self
            }

            /// Whether the component grows in a [`Flex`]($crate::layout::Flex).
            #[must_use]
            pub fn grow(mut self, grow: bool) -> Self {
                self.base.grow = Some(grow);
                self
            }

            /// HTML attributes (`class` is merged with the component's own).
            #[must_use]
            pub fn extra_attributes(mut self, attributes: serde_json::Value) -> Self {
                if let serde_json::Value::Object(attributes) = attributes {
                    self.base.extra_attributes = attributes;
                }
                self
            }

            /// PHP's `meta()`.
            #[must_use]
            pub fn meta(mut self, meta: serde_json::Value) -> Self {
                if let serde_json::Value::Object(meta) = meta {
                    self.base.meta.extend(meta);
                }
                self
            }

            /// PHP's `dense()`.
            #[must_use]
            pub fn dense(mut self) -> Self {
                self.base.dense = true;
                self
            }

            /// `gap(false)`: no gap between the children.
            #[must_use]
            pub fn gap(mut self, gap: bool) -> Self {
                self.base.no_gap = !gap;
                self
            }

            /// The fields inside show their labels inline.
            #[must_use]
            pub fn inline_label(mut self) -> Self {
                self.base.inline_label = Some(true);
                self
            }

            /// The heading level of the sections directly inside (deeper ones count on from it).
            #[must_use]
            pub fn root_heading_level(mut self, level: u8) -> Self {
                self.base.root_heading_level = Some(level);
                self
            }

            /// Sends the operation, the record's key and these record attributes (dotted paths)
            /// and `data` to the frontend (`context`), for custom renderer components.
            #[must_use]
            pub fn expose_context(mut self, record: &[&str], data: Option<serde_json::Value>) -> Self {
                self.base.expose_context = Some((record.iter().map(|attribute| (*attribute).to_owned()).collect(), data));
                self
            }
        }
    };
}

/// The builder methods of components with children.
#[macro_export]
macro_rules! container_methods {
    ($type:ty) => {
        impl $type {
            /// The child components: `schema(schema![TextInput::make("title"), …])`.
            #[must_use]
            pub fn schema(mut self, components: Vec<Box<dyn $crate::Component>>) -> Self {
                self.base.components = components;
                self
            }

            /// Same as [`schema`](Self::schema).
            #[must_use]
            pub fn components(self, components: Vec<Box<dyn $crate::Component>>) -> Self {
                self.schema(components)
            }

            /// Not ported: children are always sent with the page (see [`LayoutBase::defer_loading`]).
            #[must_use]
            pub fn defer_loading(mut self) -> Self {
                self.base.defer_loading = true;
                self
            }
        }
    };
}

/// The builder methods of components whose children nest their state: `statePath()` and
/// `relationship()`.
#[macro_export]
macro_rules! state_path_methods {
    ($type:ty) => {
        impl $type {
            /// The children's state nests under this path: `statePath('meta')` → `meta.seo`.
            #[must_use]
            pub fn state_path(mut self, path: impl Into<String>) -> Self {
                self.base.state_path = Some(path.into());
                self
            }

            /// The children edit a singular relationship of the record (`author.name`). The
            /// schema nests under the relationship's name; loading and saving the related
            /// record is up to the resource's data source.
            #[must_use]
            pub fn relationship(self, name: impl Into<String>) -> Self {
                self.state_path(name)
            }
        }
    };
}
