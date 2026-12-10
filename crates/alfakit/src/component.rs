//! Schema components: fields (they hold state) and layout (they arrange other components).
//! Every component describes itself in AlfaKit's schema contract, the JSON the React, Vue and
//! Svelte renderers read; the PHP package's `toSchema()` output is the reference
//! (`tests/fixtures`).

use serde_json::{Map, Value};

use crate::scope::Scope;
use crate::validation::FieldRules;

/// A schema component.
pub trait Component: Send + Sync + 'static {
    /// The component in the schema contract.
    fn schema(&self, scope: &Scope) -> Value;

    /// Components inside this one (layout), in order.
    fn children(&self) -> Vec<&dyn Component> {
        Vec::new()
    }

    /// The component as a field, when it holds state.
    fn as_field(&self) -> Option<&dyn Field> {
        None
    }

    /// The state path its children nest under, relative to its own container
    /// (`statePath('meta')` / `relationship('author')` on a layout component).
    fn child_state_path(&self) -> Option<&str> {
        None
    }

    /// An infolist entry's name (`TextEntry::make("name")`), read without rendering it (a
    /// RepeatableEntry's table names its columns so; rendering would run the entry's callbacks
    /// with the page's record rather than an item's).
    fn entry_name(&self) -> Option<&str> {
        None
    }

    /// Whether the component is shown for this scope (`hidden()` / `visible()`).
    fn is_visible(&self, scope: &Scope) -> bool {
        let _ = scope;
        true
    }

    /// The component in the schema contract at its place in a tree: the container's key and
    /// state path, and the component's index among same-class siblings. Layout components
    /// override this to generate PHP's keys (`section-0`, `tabs-0.tab-1`) and pass their own
    /// key and state path on to their children. The default renders [`Component::schema`]
    /// and lets the container apply what children inherit (see [`Container::adopt`]).
    fn schema_in(&self, scope: &Scope, container: &Container) -> Value {
        let mut schema = self.schema(scope);
        container.adopt(&mut schema, self.as_field().is_some());
        schema
    }

    /// What counts as "the same class" when numbering generated keys: PHP counts siblings of
    /// the same class (`Split` and `Flex` are numbered apart although both send `Flex`).
    fn key_class(&self) -> &'static str {
        std::any::type_name::<Self>()
    }
}

/// Where a component is rendered: its parent's key and state path, what it inherits from its
/// parent (`disabled()`, `inlineLabel()`), and its index among siblings of the same class.
#[derive(Clone, Debug, Default)]
pub struct Container {
    /// The parent component's key (`None` at the root of a schema).
    pub parent_key: Option<String>,
    /// The absolute state path children nest under (`statePath()` / `relationship()`).
    pub state_path: Option<String>,
    /// The parent is disabled: every child is.
    pub disabled: bool,
    /// The parent shows its fields' labels inline.
    pub inline_label: bool,
    /// The component's index among its siblings of the same class.
    pub index: usize,
    /// A key the parent chose for a component without one of its own (content slots:
    /// `section-0::footer.0`).
    pub generated: Option<String>,
    /// The heading level a section without one of its own gets here (`0` means 2: a section
    /// inside a section is one level deeper).
    pub section_level: u8,
}

impl Container {
    /// The root of a schema.
    pub fn root() -> Self {
        Self::default()
    }

    /// The key PHP generates for a component of a kebab-cased class at this position:
    /// `section-0`, or `tabs-0.tab-1` inside a parent.
    pub fn generated_key(&self, kebab: &str) -> String {
        if let Some(key) = &self.generated {
            return key.clone();
        }

        let parent = self.parent_key.as_deref().or(self.state_path.as_deref()).filter(|parent| !parent.is_empty());

        match parent {
            Some(parent) => format!("{parent}.{kebab}-{}", self.index),
            None => format!("{kebab}-{}", self.index),
        }
    }

    /// A state path relative to this container made absolute: `seo` → `meta.seo`.
    pub fn absolute_path(&self, path: &str) -> String {
        match self.state_path.as_deref().filter(|base| !base.is_empty()) {
            Some(base) => format!("{base}.{path}"),
            None => path.to_owned(),
        }
    }

    /// Applies what a child inherits from this container to a schema rendered without it: a
    /// field's key and state path nested under the container's state path, `disabled` and
    /// `inlineLabel` from a disabled or inline-label parent.
    pub fn adopt(&self, schema: &mut Value, is_field: bool) {
        let Value::Object(object) = schema else { return };

        if is_field {
            if let Some(path) = object.get("statePath").and_then(Value::as_str).map(str::to_owned) {
                let absolute = self.absolute_path(&path);

                if object.get("key").and_then(Value::as_str) == Some(path.as_str()) {
                    object.insert("key".into(), Value::String(absolute.clone()));
                }

                object.insert("statePath".into(), Value::String(absolute));
            }

            if self.inline_label && !object.contains_key("inlineLabel") {
                object.insert("inlineLabel".into(), Value::Bool(true));
            }
        }

        if self.disabled && !object.contains_key("disabled") {
            insert_after(object, "disabled", Value::Bool(true), &["label", "id", "key"]);
        }
    }

    /// The container for the children of a component with this key.
    pub fn child(&self, key: &str, state_path: Option<String>, disabled: bool, inline_label: bool) -> Self {
        Self {
            parent_key: Some(key.to_owned()),
            state_path: state_path.or_else(|| self.state_path.clone()),
            disabled: disabled || self.disabled,
            inline_label,
            index: 0,
            generated: None,
            section_level: self.section_level,
        }
    }
}

/// Inserts `key` right after the first of `after` present (keeps PHP's key order).
pub(crate) fn insert_after(object: &mut Map<String, Value>, key: &str, value: Value, after: &[&str]) {
    let position = after.iter().find_map(|anchor| object.keys().position(|existing| existing == anchor)).map_or(0, |index| index + 1);

    object.shift_insert(position, key.to_owned(), value);
}

/// A component that holds a value of the form state.
pub trait Field: Component {
    /// The state path, e.g. `title` or `address.city`.
    fn state_path(&self) -> &str;

    /// The value of a new record's form.
    fn default_state(&self, scope: &Scope) -> Value {
        let _ = scope;
        Value::Null
    }

    /// Reads the field's value from a record, for an edit or view form.
    fn hydrate(&self, record: &crate::record::Record) -> Value {
        record.get(self.state_path()).cloned().unwrap_or(Value::Null)
    }

    /// Reads the field's value from a record in the request's scope (the panel's currency and
    /// timezone, the language): what forms call. Defaults to [`Field::hydrate`]; a field whose
    /// stored value depends on the scope overrides it (`MoneyInput` in the panel's currency).
    fn hydrate_in(&self, record: &crate::record::Record, scope: &Scope) -> Value {
        let _ = scope;
        self.hydrate(record)
    }

    /// The value as it is saved, or `None` to leave the column out (`dehydrated(false)`).
    fn dehydrate(&self, value: Value, scope: &Scope) -> Option<Value> {
        let _ = scope;
        Some(value)
    }

    /// The field's validation rules for this scope.
    fn rules(&self, scope: &Scope) -> FieldRules;

    /// `live()`: changes refresh the form on the server.
    fn is_live(&self) -> bool {
        false
    }

    /// Disabled fields are neither validated nor saved.
    fn is_disabled(&self, scope: &Scope) -> bool {
        let _ = scope;
        false
    }

    /// Read-only fields save the server's value (record or default), not the browser's.
    fn is_read_only(&self, scope: &Scope) -> bool {
        let _ = scope;
        false
    }

    /// Runs the field's `afterStateUpdated` callbacks after its value changed in the browser
    /// (`POST _alfakit/schema/refresh`). Fields holding other fields (repeaters) pass the update
    /// on when `update.path` is under their own path.
    fn after_state_updated(&self, update: &mut crate::forms::StateUpdate<'_>) {
        let _ = update;
    }

    /// The relationship whose options the field shows (`Select::relationship`), loaded through
    /// the resource's data source before the form is built (see `Form::load_options`).
    fn options_relationship(&self) -> Option<&str> {
        None
    }

    /// Loads what the field shows before the form is built (file sizes and URLs).
    fn load(&self, scope: Scope) -> crate::source::BoxFuture<'_, laravel::Result<()>> {
        let _ = scope;
        Box::pin(async { Ok(()) })
    }

    /// Resolves a validated value as the browser sent it, before [`Field::dehydrate`]: the rich
    /// and Markdown editors move the images inserted while editing (`tmp:` upload keys) to their
    /// attachments disk and point them at the stored files' URLs. The default keeps the value.
    fn store_attachments(&self, value: Value, scope: Scope) -> crate::source::BoxFuture<'_, laravel::Result<Value>> {
        let _ = scope;
        Box::pin(async move { Ok(value) })
    }

    /// Finishes a validated, dehydrated value before it is saved (moves uploaded files into
    /// place). `None` leaves the column out.
    fn save(&self, value: Value, scope: Scope) -> crate::source::BoxFuture<'_, laravel::Result<Option<Value>>> {
        let _ = scope;
        Box::pin(async move { Ok(Some(value)) })
    }

    /// Fields inside this one (repeater items, builder blocks), as defined (relative paths), so
    /// the form can load their relationship options.
    fn nested_fields(&self) -> Vec<&dyn Field> {
        Vec::new()
    }

    /// Receives the options loaded for [`Field::options_relationship`].
    fn options_loaded(&self, options: Vec<(Value, String)>) {
        let _ = options;
    }

    /// Search results for `GET _alfakit/schema/options` (searchable selects).
    fn search_options(&self, query: &crate::forms::OptionsQuery) -> crate::forms::OptionsSearch {
        let _ = query;
        crate::forms::OptionsSearch::Unsupported
    }

    /// The labels of chosen values (`GET _alfakit/schema/options?values[]=…`).
    fn option_labels(&self, values: &[Value]) -> Map<String, Value> {
        let _ = values;
        Map::new()
    }
}

/// Every field of a list of components, in order, including those inside layout.
pub fn fields<'a>(components: &'a [Box<dyn Component>], scope: &Scope) -> Vec<&'a dyn Field> {
    fn walk<'a>(component: &'a dyn Component, scope: &Scope, found: &mut Vec<&'a dyn Field>) {
        if !component.is_visible(scope) {
            return;
        }

        if let Some(field) = component.as_field() {
            found.push(field);
        }

        for child in component.children() {
            walk(child, scope, found);
        }
    }

    let mut found = Vec::new();

    for component in components {
        walk(component.as_ref(), scope, &mut found);
    }

    found
}

/// [`fields`] with each field's absolute state path: a field inside a layout component with
/// `statePath('meta')` is at `meta.seo`, as [`Container::adopt`] tells the renderer.
pub fn fields_at<'a>(components: &'a [Box<dyn Component>], scope: &Scope) -> Vec<(String, &'a dyn Field)> {
    fn walk<'a>(component: &'a dyn Component, scope: &Scope, prefix: &str, found: &mut Vec<(String, &'a dyn Field)>) {
        if !component.is_visible(scope) {
            return;
        }

        if let Some(field) = component.as_field() {
            found.push((join_path(prefix, field.state_path()), field));
        }

        let prefix = match component.child_state_path().filter(|path| !path.is_empty()) {
            Some(path) => join_path(prefix, path),
            None => prefix.to_owned(),
        };

        for child in component.children() {
            walk(child, scope, &prefix, found);
        }
    }

    let mut found = Vec::new();

    for component in components {
        walk(component.as_ref(), scope, "", &mut found);
    }

    found
}

fn join_path(prefix: &str, path: &str) -> String {
    if prefix.is_empty() { path.to_owned() } else { format!("{prefix}.{path}") }
}

/// The schemas of a list of components that are visible for the scope, at the root of a schema.
pub fn schemas(components: &[Box<dyn Component>], scope: &Scope) -> Vec<Value> {
    schemas_in(components, scope, &Container::root())
}

/// The schemas of the visible components of a container. Generated keys number siblings of
/// the same class, hidden ones included (as PHP does), so keys stay stable when one hides.
pub fn schemas_in(components: &[Box<dyn Component>], scope: &Scope, container: &Container) -> Vec<Value> {
    let mut seen: Vec<&'static str> = Vec::new();
    let mut schemas = Vec::new();

    for component in components {
        let class = component.key_class();
        let index = seen.iter().filter(|other| **other == class).count();
        seen.push(class);

        if component.is_visible(scope) {
            let at = Container { index, generated: None, ..container.clone() };
            schemas.push(component.schema_in(scope, &at));
        }
    }

    schemas
}

/// Inserts `value` under `key` unless it is the default (`None`, `false`, empty).
pub(crate) fn put(object: &mut Map<String, Value>, key: &str, value: impl Into<Value>) {
    let value = value.into();

    match &value {
        Value::Null | Value::Bool(false) => {}
        Value::String(text) if text.is_empty() => {}
        Value::Array(items) if items.is_empty() => {}
        Value::Object(map) if map.is_empty() => {}
        _ => {
            object.insert(key.to_owned(), value);
        }
    }
}
