//! Infolists: a record's values shown read-only, as entries (text, icons, images, colours,
//! key-value maps, code, repeated items, custom views) in the same layout components as forms.
//! Ported from the PHP package's `Infolists\Components`; every entry sends the same JSON
//! (`tests/fixtures/infolists`). Values are formatted for the scope's
//! [`Formatting`](crate::format::Formatting) (locale, currency, timezone).

pub mod entry;
mod others;
mod repeatable;
mod text;

pub use entry::{Dynamic, EntryBase, Item};
pub use others::{CodeEntry, ColorEntry, IconEntry, ImageEntry, KeyValueEntry, ViewEntry, sanitize_css_color};
pub use repeatable::{RepeatableEntry, TableColumn};
pub use text::{EnumCase, Formatted, TextEntry};

use serde_json::{Value, json};

use crate::component::{self, Component};
use crate::scope::Scope;

/// A record's infolist: entries (and layout) in a grid, shown on its view page.
#[derive(Default)]
pub struct Infolist {
    /// `components`.
    pub components: Vec<Box<dyn Component>>,
    /// `columns`.
    pub columns: Option<Value>,
}

impl Infolist {
    /// An empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The entries: `schema(schema![TextEntry::make("title"), …])`.
    #[must_use]
    pub fn schema(mut self, components: Vec<Box<dyn Component>>) -> Self {
        self.components = components;
        self
    }

    /// `2`, or columns per breakpoint (`json!({"default": 1, "lg": 3})`).
    #[must_use]
    pub fn columns(mut self, columns: impl Into<Value>) -> Self {
        self.columns = Some(columns.into());
        self
    }

    /// The relationships the entries read (`category` for `category.name`, and repeatable
    /// entries' names), for the data source to load with the record.
    pub fn relations(&self, scope: &Scope) -> Vec<String> {
        fn collect(node: &Value, found: &mut Vec<String>) {
            let name = node.get("name").and_then(Value::as_str);
            let repeatable = node.get("type").and_then(Value::as_str) == Some("RepeatableEntry");

            if let Some(name) = name {
                let relation = match name.split_once('.') {
                    Some((relation, _)) => Some(relation),
                    None if repeatable => Some(name),
                    None => None,
                };

                if let Some(relation) = relation.filter(|relation| !found.iter().any(|existing| existing == relation)) {
                    found.push(relation.to_owned());
                }
            }

            for child in node.get("schema").and_then(Value::as_array).into_iter().flatten() {
                collect(child, found);
            }
        }

        let mut bare = scope.clone();
        bare.record = None;

        let mut found = Vec::new();

        for node in component::schemas(&self.components, &bare) {
            collect(&node, &mut found);
        }

        found
    }

    /// The infolist block of a page (`InfolistBlock` in the schema contract).
    pub fn block(&self, scope: &Scope) -> Value {
        let columns = match &self.columns {
            None => json!({ "default": 1, "lg": 2 }),
            Some(Value::Number(number)) => json!({ "default": 1, "lg": number }),
            Some(columns) => columns.clone(),
        };

        json!({
            "type": "Infolist",
            "key": "infolist",
            "components": component::schemas(&self.components, scope),
            "columns": columns,
        })
    }
}
