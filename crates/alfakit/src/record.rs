//! A record: one row as JSON, keyed by column name. Resources are described at runtime, so
//! rows are not typed structs; the application's models stay behind a [`crate::DataSource`].

use serde_json::{Map, Value};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Record {
    pub key: Value,
    pub attributes: Map<String, Value>,
}

impl Record {
    pub fn new(key: impl Into<Value>, attributes: Map<String, Value>) -> Self {
        Self { key: key.into(), attributes }
    }

    /// An attribute by dotted path: `title`, or `author.name` for a loaded relationship.
    pub fn get(&self, path: &str) -> Option<&Value> {
        let mut parts = path.split('.');
        let mut current = self.attributes.get(parts.next()?)?;

        for part in parts {
            current = current.as_object()?.get(part)?;
        }

        Some(current)
    }

    /// The attribute as display text (`null` and missing give `None`).
    pub fn text(&self, path: &str) -> Option<String> {
        match self.get(path)? {
            Value::Null => None,
            Value::String(text) => Some(text.clone()),
            other => Some(other.to_string()),
        }
    }

    /// The key as the string a URL and the client use.
    pub fn key_string(&self) -> String {
        match &self.key {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        }
    }
}
