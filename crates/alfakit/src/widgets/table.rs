//! A table inside a widget (`TableWidget`). Its query-string keys are prefixed with the widget
//! id (`latest-posts_page=2`), so it pages and searches apart from the page's own table.

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::{Widget, WidgetBase, WidgetContext, widget_methods};
use crate::scope::Scope;
use crate::source::{BoxFuture, DataSource};
use crate::tables::{Table, TableState};

type TableBuilder = Arc<dyn Fn(&Scope) -> Table + Send + Sync>;

/// A table of records in a widget.
///
/// ```
/// # use std::sync::Arc;
/// # use alfakit::prelude::*;
/// TableWidget::make("latest-posts").heading("Latest posts").model_labels("post", "posts")
///     .source(Arc::new(TableSource::new("posts")))
///     .table(|_| Table::new().columns(columns![TextColumn::make("title")]).paginated([5]));
/// ```
#[derive(Clone)]
pub struct TableWidget {
    base: WidgetBase,
    heading: Option<String>,
    model_label: String,
    plural_model_label: String,
    source: Option<Arc<dyn DataSource>>,
    table: Option<TableBuilder>,
}

widget_methods!(TableWidget);

impl TableWidget {
    /// A table widget with an id (also its query-string prefix).
    pub fn make(id: impl Into<String>) -> Self {
        Self { base: WidgetBase::new(id, "full"), heading: None, model_label: "record".into(), plural_model_label: "records".into(), source: None, table: None }
    }

    /// The table's heading.
    #[must_use]
    pub fn heading(mut self, heading: impl Into<String>) -> Self {
        self.heading = Some(heading.into());
        self
    }

    /// `post` and `posts`, for the empty state and the records' names.
    #[must_use]
    pub fn model_labels(mut self, singular: impl Into<String>, plural: impl Into<String>) -> Self {
        self.model_label = singular.into();
        self.plural_model_label = plural.into();
        self
    }

    /// Where the rows come from.
    #[must_use]
    pub fn source(mut self, source: Arc<dyn DataSource>) -> Self {
        self.source = Some(source);
        self
    }

    /// The table, built per request.
    #[must_use]
    pub fn table(mut self, table: impl Fn(&Scope) -> Table + Send + Sync + 'static) -> Self {
        self.table = Some(Arc::new(table));
        self
    }
}

/// The keys of `query` that start with `{prefix}_`, without the prefix.
pub(crate) fn prefixed_query(query: &HashMap<String, String>, prefix: &str) -> HashMap<String, String> {
    let prefix = format!("{prefix}_");

    query.iter().filter_map(|(key, value)| key.strip_prefix(&prefix).map(|name| (name.to_owned(), value.clone()))).collect()
}

/// A table block as a component's table (a widget's, a relation manager's): no page `key`, an
/// `identifier` that prefixes its query-string keys, and an optional heading.
pub(crate) fn embedded_table(mut block: Value, identifier: &str, heading: Option<&str>) -> Value {
    let Value::Object(object) = &mut block else { return block };
    let mut table = Map::new();

    object.remove("key");
    object.remove("component");
    table.insert("type".into(), object.remove("type").unwrap_or(json!("Table")));
    table.insert("identifier".into(), json!(identifier));

    if let Some(heading) = heading {
        table.insert("heading".into(), json!(heading));
    }

    table.extend(std::mem::take(object));

    Value::Object(table)
}

impl Widget for TableWidget {
    fn base(&self) -> &WidgetBase {
        &self.base
    }

    fn kind(&self) -> &str {
        "TableWidget"
    }

    fn props(&self, ctx: WidgetContext) -> BoxFuture<'_, laravel::Result<Map<String, Value>>> {
        Box::pin(async move {
            let source = self.source.clone().ok_or_else(|| laravel::abort(500))?;
            let mut table = self.table.as_ref().map_or_else(Table::new, |build| build(&ctx.scope));
            let state = TableState::from_query(&prefixed_query(&ctx.query, &self.base.id));
            table.model_label.get_or_insert_with(|| self.model_label.clone());
            table.plural_model_label.get_or_insert_with(|| self.plural_model_label.clone());
            table.record_url.get_or_insert_with(|| Arc::new(|_: &crate::record::Record| None));
            let block = table.render(&ctx.scope, &state, source.as_ref()).await?;
            let mut props = Map::new();

            props.insert("component".into(), json!(format!("widget:{}", self.base.id)));
            props.insert("table".into(), embedded_table(block, &self.base.id, self.heading.as_deref()));

            Ok(props)
        })
    }
}
