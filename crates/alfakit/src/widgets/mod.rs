//! Widgets: stats, charts, tables and custom components shown in a grid on a dashboard (or
//! above and below a resource's list). Each widget describes itself in the schema contract
//! (`WidgetSchema`); a page lays them out with [`grid`].
//!
//! Widgets are shared definitions (they live in the panel). What they show is computed per
//! request by their loader callbacks from a [`WidgetContext`]: the scope (user, record), the
//! page's query string and the dashboard's filters.
//!
//! Lazy widgets (the default) are sent as placeholders on a page's first visit; the renderer
//! loads them right after with the `alfakitLazy` deferred prop ([`lazy_components`]). Partial
//! reloads of the page (a chart filter, a table widget's paging) render them in place, and a
//! poll (`alfakitPoll`, the `X-Alfakit-Poll` header) re-renders only the widgets it names.

mod chart;
mod custom;
pub(crate) mod dashboard;
mod stats;
pub(crate) mod table;

pub use chart::ChartWidget;
pub use custom::CustomWidget;
pub use dashboard::{Dashboard, FiltersLayout};
pub use stats::{Stat, StatsOverviewWidget};
pub use table::TableWidget;

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::scope::Scope;
use crate::source::BoxFuture;

/// The deferred prop that carries lazy widgets and relation managers.
pub const LAZY_PROP: &str = "alfakitLazy";

/// The prop a poll asks for, and the header that names its targets.
pub const POLL_PROP: &str = "alfakitPoll";
/// The header that names a poll's targets (`widget:<id>`, comma-separated).
pub const POLL_HEADER: &str = "x-alfakit-poll";

/// What a widget is rendered for: the request's scope, the page's query string and the page's
/// filters. Chart widgets add their own filter values before calling their loader.
#[derive(Clone, Debug)]
pub struct WidgetContext {
    /// The request's panel, user and record.
    pub scope: Scope,
    /// The page's query string, keys as sent (`widgetFilters[sales]`, `latest_page`).
    pub query: Arc<HashMap<String, String>>,
    /// The dashboard's filters (`HasFiltersForm` / `HasFiltersAction`), by field.
    pub page_filters: Map<String, Value>,
    /// A chart's active select filter (`filters([...])`).
    pub filter: Option<String>,
    /// A chart's filters form values (`filters_form(...)`).
    pub filters: Map<String, Value>,
}

impl WidgetContext {
    /// A context for a scope, without query or filters.
    pub fn new(scope: Scope) -> Self {
        Self { scope, query: Arc::new(HashMap::new()), page_filters: Map::new(), filter: None, filters: Map::new() }
    }

    /// With the page's query string.
    #[must_use]
    pub fn with_query(mut self, query: HashMap<String, String>) -> Self {
        self.query = Arc::new(query);
        self
    }

    /// With the dashboard's filters.
    #[must_use]
    pub fn with_page_filters(mut self, filters: Map<String, Value>) -> Self {
        self.page_filters = filters;
        self
    }

    /// A value of the page's query string.
    pub fn query(&self, key: &str) -> Option<&str> {
        self.query.get(key).map(String::as_str)
    }

    /// A dashboard filter as text (`None` when empty).
    pub fn page_filter(&self, name: &str) -> Option<String> {
        match self.page_filters.get(name)? {
            Value::Null => None,
            Value::String(text) if text.is_empty() => None,
            Value::String(text) => Some(text.clone()),
            other => Some(other.to_string()),
        }
    }
}

/// Loads what a widget shows, per request: `|ctx| Box::pin(async move { … })`.
pub type Loader<T> = Arc<dyn Fn(WidgetContext) -> BoxFuture<'static, laravel::Result<T>> + Send + Sync>;

type Condition = Arc<dyn Fn(&Scope) -> bool + Send + Sync>;

/// What every widget has: its id, place and visibility.
#[derive(Clone)]
pub struct WidgetBase {
    pub(crate) id: String,
    pub(crate) sort: Option<i32>,
    pub(crate) lazy: bool,
    pub(crate) column_span: Value,
    pub(crate) visible: Option<Condition>,
}

impl WidgetBase {
    /// A widget's id and default column span.
    pub fn new(id: impl Into<String>, column_span: impl Into<Value>) -> Self {
        Self { id: id.into(), sort: None, lazy: true, column_span: column_span.into(), visible: None }
    }

    /// `{"default": span}`, or the breakpoints as given.
    pub fn column_span(&self) -> Value {
        match &self.column_span {
            Value::Object(_) => self.column_span.clone(),
            other => json!({ "default": other }),
        }
    }
}

/// The builder methods every widget shares.
macro_rules! widget_methods {
    ($type:ty) => {
        impl $type {
            /// Order on the page: lower first; widgets without one come first, in the order given.
            #[must_use]
            pub fn sort(mut self, sort: i32) -> Self {
                self.base.sort = Some(sort);
                self
            }

            /// Lazy widgets (the default) load right after the page; `lazy(false)` renders
            /// the widget with the page.
            #[must_use]
            pub fn lazy(mut self, lazy: bool) -> Self {
                self.base.lazy = lazy;
                self
            }

            /// Grid columns the widget spans: `2`, `"full"` or per breakpoint
            /// (`json!({"default": "full", "lg": 1})`).
            #[must_use]
            pub fn column_span(mut self, span: impl Into<serde_json::Value>) -> Self {
                self.base.column_span = span.into();
                self
            }

            /// Shown only to users (and records) the condition accepts (`canView()`).
            #[must_use]
            pub fn visible_when(mut self, condition: impl Fn(&$crate::Scope) -> bool + Send + Sync + 'static) -> Self {
                self.base.visible = Some(std::sync::Arc::new(condition));
                self
            }
        }
    };
}

pub(crate) use widget_methods;

/// A widget.
pub trait Widget: Send + Sync + 'static {
    /// The id, sort, laziness, span and visibility.
    fn base(&self) -> &WidgetBase;

    /// The `type` in the schema contract (`StatsOverviewWidget`, `Chart`, `TableWidget`, `View`).
    fn kind(&self) -> &str;

    /// The registered frontend component of a custom widget.
    fn view_component(&self) -> Option<&str> {
        None
    }

    /// The widget's own keys of its schema, after the envelope.
    fn props(&self, ctx: WidgetContext) -> BoxFuture<'_, laravel::Result<Map<String, Value>>>;

    /// The id: the `key`, the lazy and poll target (`widget:<id>`) and the query prefix.
    fn id(&self) -> &str {
        &self.base().id
    }

    /// Order on the page (`-1` without one).
    fn sort(&self) -> i32 {
        self.base().sort.unwrap_or(-1)
    }

    /// Whether the widget loads right after the page.
    fn is_lazy(&self) -> bool {
        self.base().lazy
    }

    /// Whether the user (`visible_when`) may see the widget.
    fn is_visible(&self, scope: &Scope) -> bool {
        self.base().visible.as_ref().is_none_or(|condition| condition(scope))
    }
}

/// A widget's full schema.
pub async fn schema(widget: &dyn Widget, ctx: WidgetContext) -> laravel::Result<Value> {
    let mut props = widget.props(ctx).await?;
    let mut object = envelope(widget);

    // `component` and `props` belong before `columnSpan`, as PHP sends them.
    let span = object.remove("columnSpan").unwrap_or(Value::Null);

    for key in ["component", "props"] {
        if let Some(value) = props.remove(key) {
            object.insert(key.into(), value);
        }
    }

    object.insert("columnSpan".into(), span);

    for (key, value) in props {
        if !value.is_null() {
            object.insert(key, value);
        }
    }

    Ok(Value::Object(object))
}

/// The stand-in of a lazy widget until its schema arrives.
pub fn lazy_schema(widget: &dyn Widget) -> Value {
    let mut object = envelope(widget);

    object.insert("lazy".into(), json!(true));

    Value::Object(object)
}

fn envelope(widget: &dyn Widget) -> Map<String, Value> {
    let mut object = Map::new();

    object.insert("type".into(), json!(widget.kind()));
    object.insert("key".into(), json!(widget.id()));
    object.insert("id".into(), json!(widget.id()));

    if let Some(component) = widget.view_component() {
        object.insert("component".into(), json!(component));
    }

    object.insert("columnSpan".into(), widget.base().column_span());

    object
}

/// How a page renders its lazy widgets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Render {
    /// A first visit: lazy widgets are placeholders, loaded by the `alfakitLazy` deferred prop.
    Placeholders,
    /// A partial reload (a filter, a table widget's paging): everything in place.
    InPlace,
}

impl Render {
    /// Placeholders on a first visit; in place on a partial reload of the page.
    pub fn for_request(headers: &laravel::axum::http::HeaderMap) -> Self {
        if headers.contains_key("x-inertia-partial-data") { Self::InPlace } else { Self::Placeholders }
    }
}

/// The visible widgets of a list, in page order.
pub fn visible<'a>(widgets: &'a [Arc<dyn Widget>], scope: &Scope) -> Vec<&'a Arc<dyn Widget>> {
    let mut visible: Vec<&Arc<dyn Widget>> = widgets.iter().filter(|widget| widget.is_visible(scope)).collect();

    visible.sort_by_key(|widget| widget.sort());

    visible
}

/// A grid of widgets (`WidgetsBlock`): `None` when none is visible.
pub async fn grid(key: &str, columns: &Value, widgets: &[Arc<dyn Widget>], ctx: &WidgetContext, render: Render) -> laravel::Result<Option<Value>> {
    let shown = visible(widgets, &ctx.scope);

    if shown.is_empty() {
        return Ok(None);
    }

    let mut schemas = Vec::with_capacity(shown.len());

    for widget in shown {
        schemas.push(if render == Render::Placeholders && widget.is_lazy() {
            lazy_schema(widget.as_ref())
        } else {
            schema(widget.as_ref(), ctx.clone()).await?
        });
    }

    Ok(Some(json!({ "type": "Widgets", "key": key, "columns": grid_columns(columns), "widgets": schemas })))
}

/// `2` → `{"default": 1, "lg": 2}`; breakpoints as given.
pub fn grid_columns(columns: &Value) -> Value {
    match columns {
        Value::Object(_) => columns.clone(),
        other => json!({ "default": 1, "lg": other }),
    }
}

/// Whether any visible widget of the lists is lazy (the page then announces `alfakitLazy`).
pub fn has_lazy(lists: &[&[Arc<dyn Widget>]], scope: &Scope) -> bool {
    lists.iter().any(|widgets| visible(widgets, scope).iter().any(|widget| widget.is_lazy()))
}

/// The schemas of the lazy widgets, keyed `widget:<id>` (the `alfakitLazy` prop).
pub async fn lazy_components(lists: &[&[Arc<dyn Widget>]], ctx: &WidgetContext) -> laravel::Result<Map<String, Value>> {
    let mut components = Map::new();

    for widgets in lists {
        for widget in visible(widgets, &ctx.scope) {
            if widget.is_lazy() {
                components.insert(format!("widget:{}", widget.id()), schema(widget.as_ref(), ctx.clone()).await?);
            }
        }
    }

    Ok(components)
}

/// The poll targets of an `X-Alfakit-Poll` header (`widget:a, table`).
pub fn poll_targets(headers: &laravel::axum::http::HeaderMap) -> Vec<String> {
    headers
        .get(POLL_HEADER)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.split(',').map(|target| target.trim().to_owned()).filter(|target| !target.is_empty()).collect())
        .unwrap_or_default()
}

/// The fresh schemas of the widgets a poll names (`alfakitPoll`); unknown targets are ignored.
pub async fn poll_components(lists: &[&[Arc<dyn Widget>]], targets: &[String], ctx: &WidgetContext) -> laravel::Result<Map<String, Value>> {
    let mut components = Map::new();

    for widgets in lists {
        for widget in visible(widgets, &ctx.scope) {
            let target = format!("widget:{}", widget.id());

            if targets.contains(&target) {
                components.insert(target, schema(widget.as_ref(), ctx.clone()).await?);
            }
        }
    }

    Ok(components)
}

/// A widget of the lists by id, if visible.
pub fn find<'a>(lists: &[&'a [Arc<dyn Widget>]], id: &str, scope: &Scope) -> Option<&'a Arc<dyn Widget>> {
    lists.iter().flat_map(|widgets| widgets.iter()).find(|widget| widget.id() == id && widget.is_visible(scope))
}

/// Text as HTML: `&`, `<`, `>`, `"` and `'` escaped (PHP's `e()`).
pub(crate) fn escape_html(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());

    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#039;"),
            other => escaped.push(other),
        }
    }

    escaped
}

/// A URL the browser may follow: relative, or `http`, `https`, `mailto` or `tel`. Anything
/// else (`javascript:`, `data:`) is dropped.
pub(crate) fn safe_url(url: &str) -> Option<String> {
    let url = url.trim();

    if url.is_empty() {
        return None;
    }

    // Browsers ignore whitespace and control characters inside a scheme (`java\tscript:`), and
    // decode entities first (`javascript&colon;`).
    let probe: String = url.replace("&colon;", ":").replace("&#58;", ":").replace("&#x3a;", ":").replace("&#x3A;", ":").chars().filter(|character| !character.is_control() && !character.is_whitespace() && *character != '\u{200b}' && *character != '\u{feff}').collect();
    let before_path = probe.split(['/', '?', '#']).next().unwrap_or_default();

    match before_path.split_once(':') {
        None => Some(url.to_owned()),
        Some((scheme, _)) if ["http", "https", "mailto", "tel"].contains(&scheme.to_ascii_lowercase().as_str()) => Some(url.to_owned()),
        Some(_) => None,
    }
}
