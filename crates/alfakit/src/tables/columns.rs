//! Table columns. Each column knows its schema and how to render a record's cell.

use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::component::put;
use crate::record::Record;
use crate::scope::Scope;

pub trait Column: Send + Sync + 'static {
    fn name(&self) -> &str;
    fn schema(&self, scope: &Scope) -> Value;
    fn cell(&self, record: &Record, scope: &Scope) -> Value;
    fn is_sortable(&self) -> bool {
        false
    }
    fn is_searchable(&self) -> bool {
        false
    }
}

type Format = Arc<dyn Fn(&Value, &Record) -> Value + Send + Sync>;

/// A column of text: the record's value, or `author.name` for a loaded relationship.
pub struct TextColumn {
    name: String,
    label: Option<String>,
    sortable: bool,
    searchable: bool,
    badge: bool,
    format: Option<Format>,
}

impl TextColumn {
    pub fn make(name: impl Into<String>) -> Self {
        Self { name: name.into(), label: None, sortable: false, searchable: false, badge: false, format: None }
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[must_use]
    pub fn sortable(mut self) -> Self {
        self.sortable = true;
        self
    }

    #[must_use]
    pub fn searchable(mut self) -> Self {
        self.searchable = true;
        self
    }

    #[must_use]
    pub fn badge(mut self) -> Self {
        self.badge = true;
        self
    }

    /// Changes what a cell shows: `format_state_using(|state, record| …)`.
    #[must_use]
    pub fn format_state_using(mut self, format: impl Fn(&Value, &Record) -> Value + Send + Sync + 'static) -> Self {
        self.format = Some(Arc::new(format));
        self
    }
}

impl Column for TextColumn {
    fn name(&self) -> &str {
        &self.name
    }

    fn schema(&self, _scope: &Scope) -> Value {
        let mut object = Map::new();

        object.insert("type".into(), json!("TextColumn"));
        object.insert("name".into(), json!(self.name));
        object.insert("label".into(), json!(self.label.clone().unwrap_or_else(|| crate::forms::FieldBase::new(self.name.clone()).label())));
        put(&mut object, "sortable", self.sortable);
        put(&mut object, "badge", self.badge);

        Value::Object(object)
    }

    fn cell(&self, record: &Record, _scope: &Scope) -> Value {
        let state = record.get(&self.name).cloned().unwrap_or(Value::Null);
        let state = match &self.format {
            Some(format) => format(&state, record),
            None => state,
        };

        json!({ "state": state })
    }

    fn is_sortable(&self) -> bool {
        self.sortable
    }

    fn is_searchable(&self) -> bool {
        self.searchable
    }
}

/// `columns![TextColumn::make("title"), …]`
#[macro_export]
macro_rules! columns {
    ($($column:expr),* $(,)?) => {
        vec![$(Box::new($column) as Box<dyn $crate::tables::Column>),*]
    };
}
