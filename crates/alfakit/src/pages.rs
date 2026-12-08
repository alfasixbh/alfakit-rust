//! Pages that are not a resource's: custom pages (`impl Page`) and the dashboard. Each renders
//! as `Alfakit/Page` with its own title, header actions and content blocks.
//!
//! ```ignore
//! struct Reports;
//!
//! impl Page for Reports {
//!     fn slug(&self) -> &str { "reports" }
//!     fn title(&self, scope: &Scope) -> String { scope.t("app.reports") }
//!     fn content(&self, scope: &Scope) -> BoxFuture<'_, laravel::Result<Vec<Value>>> {
//!         Box::pin(async { Ok(vec![pages::schema_block(&schema![…], scope)]) })
//!     }
//! }
//!
//! Panel::<User>::new("admin").page(Reports)
//! ```

use std::sync::Arc;

use serde_json::{Value, json};

use crate::actions::Action;
use crate::component::{self, Component};
use crate::record::Record;
use crate::scope::Scope;
use crate::source::{BoxFuture, DataSource, ListQuery, Paginated};

/// A custom page of a panel, at `/{panel}/{slug}`.
pub trait Page: Send + Sync + 'static {
    /// The URL segment: `reports` (one segment; it must not be a resource slug).
    fn slug(&self) -> &str;

    /// The title (browser tab, breadcrumb, navigation label by default).
    fn title(&self, scope: &Scope) -> String;

    /// The page heading (default: the title).
    fn heading(&self, scope: &Scope) -> Option<String> {
        let _ = scope;
        None
    }

    fn subheading(&self, scope: &Scope) -> Option<String> {
        let _ = scope;
        None
    }

    /// `app` (default), `auth`, `blank` or `fullscreen`.
    fn layout(&self) -> &str {
        "app"
    }

    /// The page's max content width (`7xl`, `full`, …).
    fn max_content_width(&self) -> Option<&str> {
        None
    }

    /// The navigation label (default: the title).
    fn navigation_label(&self, scope: &Scope) -> String {
        self.title(scope)
    }

    fn navigation_icon(&self) -> Option<&str> {
        None
    }

    fn navigation_group(&self) -> Option<&str> {
        None
    }

    fn navigation_sort(&self) -> i32 {
        0
    }

    /// A badge next to the navigation item (a count or short text).
    fn navigation_badge(&self, scope: &Scope) -> Option<Value> {
        let _ = scope;
        None
    }

    /// `false` keeps the page out of the navigation (it is still reachable by URL).
    fn should_register_navigation(&self) -> bool {
        true
    }

    /// Whether the user may open the page (403 otherwise).
    fn can_access(&self, scope: &Scope) -> BoxFuture<'_, bool> {
        let _ = scope;
        Box::pin(async { true })
    }

    /// Buttons in the page header. Actions with a handler run through the action endpoint.
    fn header_actions(&self, scope: &Scope) -> Vec<Action> {
        let _ = scope;
        Vec::new()
    }

    /// The content blocks (`ContentBlock[]`): a schema ([`schema_block`]), widgets, a table…
    fn content(&self, scope: &Scope) -> BoxFuture<'_, laravel::Result<Vec<Value>>> {
        let _ = scope;
        Box::pin(async { Ok(Vec::new()) })
    }
}

/// A `Schema` content block (`{"type": "Schema", "key": "content", "components": […]}`):
/// layout and text components shown on a custom page.
pub fn schema_block(components: &[Box<dyn Component>], scope: &Scope) -> Value {
    json!({ "type": "Schema", "key": "content", "components": component::schemas(components, scope) })
}

/// What the dashboard shows: content blocks built per request (the widgets area fills it).
pub type DashboardContent = Arc<dyn Fn(Scope) -> BoxFuture<'static, laravel::Result<Vec<Value>>> + Send + Sync>;

/// The dashboard page at the panel's root (`Panel::dashboard`).
#[derive(Clone, Default)]
pub struct Dashboard {
    pub(crate) title: Option<String>,
    pub(crate) icon: Option<String>,
    pub(crate) sort: Option<i32>,
    pub(crate) content: Option<DashboardContent>,
}

impl Dashboard {
    /// A dashboard titled "Dashboard" with no content.
    pub fn new() -> Self {
        Self::default()
    }

    /// The title (default: "Dashboard", translated).
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// The navigation icon (`layout-dashboard`).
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

    /// The dashboard's content blocks (for example a `Widgets` block), built per request.
    #[must_use]
    pub fn content(mut self, content: impl Fn(Scope) -> BoxFuture<'static, laravel::Result<Vec<Value>>> + Send + Sync + 'static) -> Self {
        self.content = Some(Arc::new(content));
        self
    }
}

/// The data source of a page's header actions: pages have no records of their own.
pub(crate) struct NoRecords;

impl DataSource for NoRecords {
    fn list(&self, _query: ListQuery) -> BoxFuture<'_, laravel::Result<Paginated>> {
        Box::pin(async { Ok(Paginated { records: Vec::new(), total: 0 }) })
    }

    fn find(&self, _key: Value, _with: Vec<String>) -> BoxFuture<'_, laravel::Result<Option<Record>>> {
        Box::pin(async { Ok(None) })
    }

    fn create(&self, _attributes: serde_json::Map<String, Value>) -> BoxFuture<'_, laravel::Result<Value>> {
        Box::pin(async { Err(laravel::abort(404)) })
    }

    fn update(&self, _key: Value, _attributes: serde_json::Map<String, Value>) -> BoxFuture<'_, laravel::Result<()>> {
        Box::pin(async { Err(laravel::abort(404)) })
    }

    fn delete(&self, _key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        Box::pin(async { Err(laravel::abort(404)) })
    }
}
