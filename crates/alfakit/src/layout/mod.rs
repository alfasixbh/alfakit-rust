//! Layout components: they arrange other components and hold no state.

use serde_json::{Value, json};

use crate::component::{self, Component, put};
use crate::scope::Scope;

/// A titled group of components.
pub struct Section {
    heading: String,
    description: Option<String>,
    columns: Option<Value>,
    collapsible: bool,
    components: Vec<Box<dyn Component>>,
}

impl Section {
    pub fn make(heading: impl Into<String>) -> Self {
        Self { heading: heading.into(), description: None, columns: None, collapsible: false, components: Vec::new() }
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    #[must_use]
    pub fn columns(mut self, columns: impl Into<Value>) -> Self {
        self.columns = Some(columns.into());
        self
    }

    #[must_use]
    pub fn collapsible(mut self) -> Self {
        self.collapsible = true;
        self
    }

    #[must_use]
    pub fn schema(mut self, components: Vec<Box<dyn Component>>) -> Self {
        self.components = components;
        self
    }
}

impl Component for Section {
    fn schema(&self, scope: &Scope) -> Value {
        let mut object = serde_json::Map::new();

        object.insert("type".into(), json!("Section"));
        object.insert("key".into(), json!(format!("section-{}", slug(&self.heading))));
        object.insert("heading".into(), json!(self.heading));
        put(&mut object, "description", self.description.clone());
        put(&mut object, "columns", self.columns.clone());
        put(&mut object, "collapsible", self.collapsible);
        object.insert("schema".into(), Value::Array(component::schemas(&self.components, scope)));

        Value::Object(object)
    }

    fn children(&self) -> Vec<&dyn Component> {
        self.components.iter().map(AsRef::as_ref).collect()
    }
}

/// Components in a grid.
pub struct Grid {
    columns: Value,
    components: Vec<Box<dyn Component>>,
}

impl Grid {
    pub fn make(columns: impl Into<Value>) -> Self {
        Self { columns: columns.into(), components: Vec::new() }
    }

    #[must_use]
    pub fn schema(mut self, components: Vec<Box<dyn Component>>) -> Self {
        self.components = components;
        self
    }
}

impl Component for Grid {
    fn schema(&self, scope: &Scope) -> Value {
        json!({ "type": "Grid", "key": "grid", "columns": self.columns, "schema": component::schemas(&self.components, scope) })
    }

    fn children(&self) -> Vec<&dyn Component> {
        self.components.iter().map(AsRef::as_ref).collect()
    }
}

fn slug(text: &str) -> String {
    text.to_lowercase().split(|character: char| !character.is_alphanumeric()).filter(|part| !part.is_empty()).collect::<Vec<_>>().join("-")
}
