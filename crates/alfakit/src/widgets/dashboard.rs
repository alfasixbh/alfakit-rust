//! The panel's dashboard: a page of widgets at the panel's root, with optional filters the
//! widgets read (`ctx.page_filters`).

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::Widget;
use crate::forms::Form;
use crate::scope::Scope;
use crate::source::BoxFuture;

/// Translation keys of the dashboard's filter actions.
pub(crate) mod text {
    pub const APPLY: &str = "dashboard.filters.apply";
    pub const RESET: &str = "dashboard.filters.reset";
    pub const FILTER: &str = "dashboard.filters.label";
    pub const CANCEL: &str = "actions.modal.cancel";
}

/// Where a dashboard's filters are edited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FiltersLayout {
    /// A form above the widgets, with "Apply filters" (`HasFiltersForm`).
    Form,
    /// A "Filter" header button opening a slide-over (`HasFiltersAction`).
    Action,
}

type FormBuilder = Arc<dyn Fn(&Scope) -> Form + Send + Sync>;

/// What the dashboard shows above its widgets: content blocks built per request.
pub type DashboardContent = Arc<dyn Fn(Scope) -> BoxFuture<'static, laravel::Result<Vec<Value>>> + Send + Sync>;

/// The dashboard page at the panel's root (`Panel::dashboard`): its navigation item, content
/// blocks built per request ([`Dashboard::content`]), and its widgets and filters.
///
/// ```
/// # use std::sync::Arc;
/// # use alfakit::prelude::*;
/// # fn panel<User: HasPanelUser>(stats: StatsOverviewWidget, chart: ChartWidget) -> Panel<User> {
/// Panel::<User>::new("admin").dashboard(
///     Dashboard::new().columns(2).widgets(vec![Arc::new(stats), Arc::new(chart)])
///         .filters_form(|_| Form::new().schema(schema![Select::make("status").options([("draft", "Draft"), ("published", "Published")])])),
/// )
/// # }
/// ```
#[derive(Clone)]
pub struct Dashboard {
    pub(crate) title: Option<String>,
    pub(crate) icon: Option<String>,
    pub(crate) sort: Option<i32>,
    pub(crate) content: Option<DashboardContent>,
    pub(crate) columns: Value,
    pub(crate) widgets: Vec<Arc<dyn Widget>>,
    pub(crate) header_widgets: Vec<Arc<dyn Widget>>,
    pub(crate) footer_widgets: Vec<Arc<dyn Widget>>,
    pub(crate) header_columns: Value,
    pub(crate) footer_columns: Value,
    pub(crate) filters: Option<(FiltersLayout, FormBuilder)>,
    pub(crate) filters_in_session: bool,
}

impl Default for Dashboard {
    fn default() -> Self {
        Self {
            title: None,
            icon: None,
            sort: None,
            content: None,
            columns: json!(2),
            widgets: Vec::new(),
            header_widgets: Vec::new(),
            footer_widgets: Vec::new(),
            header_columns: json!(2),
            footer_columns: json!(2),
            filters: None,
            filters_in_session: true,
        }
    }
}

impl Dashboard {
    /// A dashboard titled "Dashboard" (translated), two columns, no widgets.
    pub fn new() -> Self {
        Self::default()
    }

    /// The page title and navigation label (default: "Dashboard", translated).
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// The title for a request: the set one, or "Dashboard" in the request's language.
    pub fn title_for(&self, scope: &Scope) -> String {
        self.title.clone().unwrap_or_else(|| scope.t("panel.dashboard.title"))
    }

    /// The navigation item's Lucide icon (`layout-dashboard`).
    #[must_use]
    pub fn navigation_icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// The navigation order (-2, first).
    #[must_use]
    pub fn navigation_sort(mut self, sort: i32) -> Self {
        self.sort = Some(sort);
        self
    }

    /// Content blocks shown above the widgets, built per request.
    #[must_use]
    pub fn content(mut self, content: impl Fn(Scope) -> BoxFuture<'static, laravel::Result<Vec<Value>>> + Send + Sync + 'static) -> Self {
        self.content = Some(Arc::new(content));
        self
    }

    /// Grid columns of the widgets: `2` (from `lg` up), or per breakpoint.
    #[must_use]
    pub fn columns(mut self, columns: impl Into<Value>) -> Self {
        self.columns = columns.into();
        self
    }

    /// The widgets of the main grid.
    #[must_use]
    pub fn widgets(mut self, widgets: Vec<Arc<dyn Widget>>) -> Self {
        self.widgets = widgets;
        self
    }

    /// Widgets above the main grid, in a grid of their own.
    #[must_use]
    pub fn header_widgets(mut self, widgets: Vec<Arc<dyn Widget>>) -> Self {
        self.header_widgets = widgets;
        self
    }

    /// Widgets below the main grid.
    #[must_use]
    pub fn footer_widgets(mut self, widgets: Vec<Arc<dyn Widget>>) -> Self {
        self.footer_widgets = widgets;
        self
    }

    /// Grid columns of the header widgets.
    #[must_use]
    pub fn header_widgets_columns(mut self, columns: impl Into<Value>) -> Self {
        self.header_columns = columns.into();
        self
    }

    /// Grid columns of the footer widgets.
    #[must_use]
    pub fn footer_widgets_columns(mut self, columns: impl Into<Value>) -> Self {
        self.footer_columns = columns.into();
        self
    }

    /// A filters form above the widgets (`HasFiltersForm`), built per request.
    #[must_use]
    pub fn filters_form(mut self, form: impl Fn(&Scope) -> Form + Send + Sync + 'static) -> Self {
        self.filters = Some((FiltersLayout::Form, Arc::new(form)));
        self
    }

    /// A "Filter" header button with the filters in a slide-over (`HasFiltersAction`).
    #[must_use]
    pub fn filters_action(mut self, form: impl Fn(&Scope) -> Form + Send + Sync + 'static) -> Self {
        self.filters = Some((FiltersLayout::Action, Arc::new(form)));
        self
    }

    /// Keep the filters in the session (the default) or in the URL (`?filters[status]=paid`).
    #[must_use]
    pub fn persists_filters_in_session(mut self, persists: bool) -> Self {
        self.filters_in_session = persists;
        self
    }

    /// All widget lists: header, main, footer.
    pub(crate) fn lists(&self) -> [&[Arc<dyn Widget>]; 3] {
        [&self.header_widgets, &self.widgets, &self.footer_widgets]
    }

    pub(crate) fn filters_form_for(&self, scope: &Scope) -> Option<(FiltersLayout, Form)> {
        self.filters.as_ref().map(|(layout, build)| (*layout, build(scope)))
    }

    /// The session key of the filters.
    pub(crate) fn session_key(panel: &str) -> String {
        format!("alfakit-dashboard-filters.{panel}.dashboard")
    }

    /// The filters kept in the URL: `filters[field]=value` for the form's own fields.
    pub(crate) fn query_filters(query: &HashMap<String, String>, fields: &[String]) -> Map<String, Value> {
        let mut filters = Map::new();

        for field in fields {
            if let Some(value) = query.get(&format!("filters[{field}]")) {
                filters.insert(field.clone(), Value::String(value.clone()));
            }
        }

        filters
    }
}

/// The filter values that count as set (not null, `""` or `[]`).
pub(crate) fn applied(filters: &Map<String, Value>) -> Map<String, Value> {
    filters
        .iter()
        .filter(|(_, value)| match value {
            Value::Null => false,
            Value::String(text) => !text.is_empty(),
            Value::Array(items) => !items.is_empty(),
            _ => true,
        })
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}
