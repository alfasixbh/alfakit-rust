//! `RepeatableEntry`: the same entries for each item of a list (related records, a JSON
//! array), as cards, a grid or a table.

use serde_json::{Map, Value, json};

use super::entry::EntryBase;
use crate::component::{self, Component, Container};
use crate::entry_methods;
use crate::layout::Spec;
use crate::record::Record;
use crate::scope::Scope;

/// A column of a [`RepeatableEntry`] table: its header, width and alignment.
#[derive(Clone, Debug)]
pub struct TableColumn {
    label: String,
    width: Option<String>,
    alignment: Option<String>,
}

impl TableColumn {
    /// A new component (PHP's `make()`).
    pub fn make(label: impl Into<String>) -> Self {
        Self { label: label.into(), width: None, alignment: None }
    }

    /// A CSS width (`6rem`).
    #[must_use]
    pub fn width(mut self, width: impl Into<String>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// `start`, `center`, `end`.
    #[must_use]
    pub fn alignment(mut self, alignment: impl Into<String>) -> Self {
        self.alignment = Some(alignment.into());
        self
    }
}

/// Entries repeated for each item of the state.
pub struct RepeatableEntry {
    pub(crate) entry: EntryBase,
    contained: bool,
    grid: Option<Value>,
    table: Vec<TableColumn>,
}

entry_methods!(RepeatableEntry);

impl RepeatableEntry {
    /// A new component (PHP's `make()`).
    pub fn make(name: impl Into<String>) -> Self {
        Self { entry: EntryBase::new(name), contained: true, grid: None, table: Vec::new() }
    }

    /// The entries of each item.
    #[must_use]
    pub fn schema(mut self, components: Vec<Box<dyn Component>>) -> Self {
        self.entry.base.components = components;
        self
    }

    /// The columns of each item's grid: a number (from `lg` up) or per breakpoint.
    #[must_use]
    pub fn columns(mut self, columns: impl Into<Value>) -> Self {
        self.entry.base.columns = Some(columns.into());
        self
    }

    /// `contained(false)`: no card around each item.
    #[must_use]
    pub fn contained(mut self, contained: bool) -> Self {
        self.contained = contained;
        self
    }

    /// The items in a grid: a number of columns (from `lg` up) or per breakpoint.
    #[must_use]
    pub fn grid(mut self, columns: impl Into<Value>) -> Self {
        let columns = columns.into();
        self.grid = Some(match columns {
            Value::Number(number) => json!({ "default": 1, "lg": number }),
            other => other,
        });
        self
    }

    /// The items as table rows; one column per entry, in order.
    #[must_use]
    pub fn table(mut self, columns: Vec<TableColumn>) -> Self {
        self.table = columns;
        self
    }

    /// The scope an item's entries are rendered in: the item as the record (a related record)
    /// or as the raw state (`value` for a scalar).
    fn item_scope(scope: &Scope, item: &Value) -> Scope {
        let mut item_scope = scope.clone();

        match item {
            Value::Object(attributes) => {
                item_scope.record = Some(Record::new(attributes.get("id").cloned().unwrap_or(Value::Null), attributes.clone()));
            }
            scalar => {
                let mut state = Map::new();
                state.insert("value".into(), scalar.clone());
                item_scope.record = None;
                item_scope.state = state;
            }
        }

        item_scope
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        let state = self.entry.raw_state(scope, container);
        let items = match &state {
            Value::Array(items) => items.clone(),
            Value::Object(map) => map.values().cloned().collect(),
            _ => Vec::new(),
        };

        let items: Vec<Value> = items.iter().map(|item| Value::Array(component::schemas(&self.entry.base.components, &Self::item_scope(scope, item)))).collect();

        let table: Vec<Value> = self
            .table
            .iter()
            .enumerate()
            .map(|(index, column)| {
                // The entry's name, not its schema: rendering it here would run its callbacks
                // with the page's record (PHP's typed `$record` closures crashed on it).
                let name = self.entry.base.components.get(index).and_then(|component| component.entry_name()).map(|name| json!(name));
                let mut object = Map::new();
                object.insert("label".into(), json!(column.label));

                if let Some(name) = name {
                    object.insert("name".into(), name);
                }

                if let Some(width) = &column.width {
                    object.insert("width".into(), json!(width));
                }

                if let Some(alignment) = &column.alignment {
                    object.insert("alignment".into(), json!(alignment));
                }

                Value::Object(object)
            })
            .collect();

        let props = vec![
            ("schema", Value::Null),
            ("items", Value::Array(items)),
            ("contained", json!(self.contained)),
            ("grid", self.grid.clone().unwrap_or(Value::Null)),
            ("table", if table.is_empty() { Value::Null } else { Value::Array(table) }),
        ];

        let mut schema =
            self.entry.render(&Spec { kind: "RepeatableEntry", kebab: "repeatable-entry", default_columns: json!({ "default": 1, "lg": 2 }) }, scope, container, props, Value::Null, Value::Null);

        if let Value::Object(object) = &mut schema {
            object.shift_remove("dense");
            object.shift_remove("gap");
        }

        schema
    }
}
