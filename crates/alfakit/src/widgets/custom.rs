//! A custom widget: a frontend component registered with `createAlfakit({ components })`,
//! given props computed on the server (`View` in the schema contract).

use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::{Loader, Widget, WidgetBase, WidgetContext, widget_methods};
use crate::source::BoxFuture;

/// A widget rendered by a registered frontend component.
///
/// ```
/// # use alfakit::prelude::*;
/// # use serde_json::json;
/// CustomWidget::make("sales-map", "SalesMap").column_span(2).view_data(|ctx| Box::pin(async move {
///     Ok(json!({ "regions": { "north": 3 } }))
/// }));
/// ```
#[derive(Clone)]
pub struct CustomWidget {
    base: WidgetBase,
    component: String,
    view_data: Option<Loader<Value>>,
}

widget_methods!(CustomWidget);

impl CustomWidget {
    /// A widget rendered by the frontend `component`.
    pub fn make(id: impl Into<String>, component: impl Into<String>) -> Self {
        Self { base: WidgetBase::new(id, 1), component: component.into(), view_data: None }
    }

    /// The component's props, per request (an object).
    #[must_use]
    pub fn view_data(mut self, data: impl Fn(WidgetContext) -> BoxFuture<'static, laravel::Result<Value>> + Send + Sync + 'static) -> Self {
        self.view_data = Some(Arc::new(data));
        self
    }
}

impl Widget for CustomWidget {
    fn base(&self) -> &WidgetBase {
        &self.base
    }

    fn kind(&self) -> &str {
        "View"
    }

    fn view_component(&self) -> Option<&str> {
        Some(&self.component)
    }

    fn props(&self, ctx: WidgetContext) -> BoxFuture<'_, laravel::Result<Map<String, Value>>> {
        Box::pin(async move {
            let data = match &self.view_data {
                Some(load) => load(ctx).await?,
                // PHP sends an empty array for a component without data.
                None => json!([]),
            };
            let mut props = Map::new();

            props.insert("props".into(), if data.as_object().is_some_and(Map::is_empty) { json!([]) } else { data });

            Ok(props)
        })
    }
}
