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

    /// Whether the component is shown for this scope (`hidden()` / `visible()`).
    fn is_visible(&self, scope: &Scope) -> bool {
        let _ = scope;
        true
    }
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

/// The schemas of a list of components that are visible for the scope.
pub fn schemas(components: &[Box<dyn Component>], scope: &Scope) -> Vec<Value> {
    components.iter().filter(|component| component.is_visible(scope)).map(|component| component.schema(scope)).collect()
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
