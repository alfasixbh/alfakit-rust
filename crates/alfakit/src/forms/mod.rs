//! Forms: fields in a layout, filled from a record and saved back through a data source.

mod base;
mod fields;

pub use base::{FieldBase, Flag};
pub use fields::{Select, TextInput, Textarea, Toggle};

use serde_json::{Map, Value, json};

use crate::component::{self, Component};
use crate::scope::Scope;

/// A form: its components and how many grid columns they share.
#[derive(Default)]
pub struct Form {
    pub components: Vec<Box<dyn Component>>,
    pub columns: Option<Value>,
}

impl Form {
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn schema(mut self, components: Vec<Box<dyn Component>>) -> Self {
        self.components = components;
        self
    }

    /// `2`, or columns per breakpoint (`json!({"default": 1, "lg": 2})`).
    #[must_use]
    pub fn columns(mut self, columns: impl Into<Value>) -> Self {
        self.columns = Some(columns.into());
        self
    }

    /// The state of a new record: each field's default.
    pub fn default_state(&self, scope: &Scope) -> Map<String, Value> {
        component::fields(&self.components, scope)
            .into_iter()
            .map(|field| (field.state_path().to_owned(), field.default_state(scope)))
            .collect()
    }

    /// The state of a record's form.
    pub fn state_of(&self, record: &crate::record::Record, scope: &Scope) -> Map<String, Value> {
        component::fields(&self.components, scope)
            .into_iter()
            .map(|field| (field.state_path().to_owned(), field.hydrate(record)))
            .collect()
    }

    /// The form block of a page (`FormBlock` in the schema contract).
    pub fn block(&self, scope: &Scope, operation: &str, state: Map<String, Value>, actions: Vec<Value>) -> Value {
        json!({
            "type": "Form",
            "key": "form",
            "component": "form",
            "operation": operation,
            "components": component::schemas(&self.components, scope),
            "state": state,
            "columns": self.columns.clone().unwrap_or(json!({ "default": 1, "lg": 2 })),
            "actions": actions,
        })
    }

    /// Validates submitted data with every visible field's rules and returns what is saved.
    pub async fn validated(&self, data: &Map<String, Value>, scope: &Scope) -> laravel::Result<Result<Map<String, Value>, Map<String, Value>>> {
        let fields = component::fields(&self.components, scope);
        let rules = fields.iter().map(|field| (field.state_path().to_owned(), field.rules(scope))).collect();

        if let Err(errors) = crate::validation::validate(data, rules).await? {
            return Ok(Err(errors));
        }

        let mut values = Map::new();

        for field in fields {
            let value = data.get(field.state_path()).cloned().unwrap_or(Value::Null);

            if let Some(value) = field.dehydrate(value, scope) {
                values.insert(field.state_path().to_owned(), value);
            }
        }

        Ok(Ok(values))
    }
}

/// Boxes a component for a schema list: `vec![boxed(TextInput::make("title")), …]`, or use
/// the [`schema!`](crate::schema) macro.
pub fn boxed(component: impl Component) -> Box<dyn Component> {
    Box::new(component)
}

/// `schema![TextInput::make("title"), Textarea::make("body")]`
#[macro_export]
macro_rules! schema {
    ($($component:expr),* $(,)?) => {
        vec![$(Box::new($component) as Box<dyn $crate::Component>),*]
    };
}
