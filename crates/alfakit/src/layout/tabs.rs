//! Tabs and their tabs.

use serde_json::{Value, json};

use super::base::{LayoutBase, Spec, flag};
use crate::component::{Component, Container};
use crate::scope::Scope;
use crate::{container_methods, layout_methods, state_path_methods};

/// Components in tabs: `Tabs::make("Settings").tabs(vec![Tab::make("General").schema(…)])`.
pub struct Tabs {
    pub(crate) base: LayoutBase,
    tabs: Vec<Tab>,
    active_tab: u32,
    contained: bool,
    vertical: bool,
    query_string_key: Option<String>,
    scrollable: bool,
    persist_tab: Option<String>,
}

layout_methods!(Tabs);

impl Tabs {
    /// Tabs with a label (for screen readers); [`Tabs::untitled`] for none.
    pub fn make(label: impl Into<String>) -> Self {
        let mut tabs = Self::untitled();
        tabs.base.label = Some(label.into());
        tabs
    }

    /// PHP's `untitled()`.
    pub fn untitled() -> Self {
        Self {
            base: LayoutBase { column_span: Some(json!("full")), ..LayoutBase::default() },
            tabs: Vec::new(),
            active_tab: 1,
            contained: false,
            vertical: false,
            query_string_key: None,
            scrollable: true,
            persist_tab: None,
        }
    }

    /// PHP's `tabs()`.
    #[must_use]
    pub fn tabs(mut self, tabs: Vec<Tab>) -> Self {
        self.tabs = tabs;
        self
    }

    /// The tab open at first (1-based).
    #[must_use]
    pub fn active_tab(mut self, tab: u32) -> Self {
        self.active_tab = tab;
        self
    }

    /// PHP's `contained()`.
    #[must_use]
    pub fn contained(mut self) -> Self {
        self.contained = true;
        self
    }

    /// PHP's `vertical()`.
    #[must_use]
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }

    /// The open tab is kept in the URL's query string under `key` (`tab` by default).
    #[must_use]
    pub fn persist_tab_in_query_string(mut self, key: impl Into<String>) -> Self {
        self.query_string_key = Some(key.into());
        self
    }

    /// `scrollable(false)`: the tab list wraps rather than scrolls.
    #[must_use]
    pub fn scrollable(mut self, scrollable: bool) -> Self {
        self.scrollable = scrollable;
        self
    }

    /// The renderer remembers the open tab, in `local` or `session` storage.
    #[must_use]
    pub fn persist_tab(mut self, storage: &str) -> Self {
        self.persist_tab = Some(if storage == "session" { "session" } else { "local" }.into());
        self
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        let spec = Spec { kind: "Tabs", kebab: "tabs", default_columns: json!({ "default": 1 }) };
        let key = self.base.key(spec.kebab, container);
        let inner = self.base.child_container(&key, scope, container);
        let mut taken: Vec<String> = Vec::new();
        let mut schemas = Vec::new();

        for (index, tab) in self.tabs.iter().enumerate() {
            let at = Container { index, ..inner.clone() };
            let query_value = self.query_string_key.is_some().then(|| {
                let own = tab.own_query_value(&at);
                let mut unique = own.clone();
                let mut suffix = 2;

                while taken.contains(&unique) {
                    unique = format!("{own}-{suffix}");
                    suffix += 1;
                }

                taken.push(unique.clone());
                unique
            });

            if tab.base.is_visible(scope) {
                schemas.push(tab.render(scope, &at, query_value));
            }
        }

        let props = vec![
            ("schema", if self.tabs.is_empty() { Value::Null } else { Value::Array(schemas) }),
            ("activeTab", json!(self.active_tab)),
            ("contained", flag(self.contained)),
            ("vertical", flag(self.vertical)),
            ("queryStringKey", json!(self.query_string_key)),
            ("scrollable", if self.scrollable { Value::Null } else { json!(false) }),
            ("persistTab", self.persist_tab.as_ref().map_or(Value::Null, |storage| json!({ "key": format!("alfakit.tabs.{}", self.base.id.as_deref().unwrap_or(&key)), "storage": storage }))),
        ];

        let mut schema = self.base.render_with_key(&spec, &key, scope, container, props);

        // The tabs are the children (PHP's `schema()`): `columns` sits with the base keys.
        if let Value::Object(object) = &mut schema
            && !self.tabs.is_empty()
        {
            let position = object.keys().position(|existing| existing == "columnSpan").unwrap_or(object.len());
            object.shift_insert(position, "columns".into(), self.base.columns(&spec.default_columns));
        }

        schema
    }
}

impl Component for Tabs {
    fn schema(&self, scope: &Scope) -> Value {
        self.render(scope, &Container::root())
    }

    fn schema_in(&self, scope: &Scope, container: &Container) -> Value {
        self.render(scope, container)
    }

    fn children(&self) -> Vec<&dyn Component> {
        self.tabs.iter().map(|tab| tab as &dyn Component).collect()
    }

    fn child_state_path(&self) -> Option<&str> {
        self.base.state_path.as_deref()
    }

    fn is_visible(&self, scope: &Scope) -> bool {
        self.base.is_visible(scope)
    }
}

/// One tab of [`Tabs`].
pub struct Tab {
    pub(crate) base: LayoutBase,
    icon: Option<String>,
    icon_after: bool,
    badge: Option<Value>,
    badge_color: Option<String>,
    badge_tooltip: Option<String>,
}

layout_methods!(Tab);
container_methods!(Tab);
state_path_methods!(Tab);

impl Tab {
    /// A new component (PHP's `make()`).
    pub fn make(label: impl Into<String>) -> Self {
        Self {
            base: LayoutBase { label: Some(label.into()), columns: Some(json!({ "default": 1, "lg": 2 })), ..LayoutBase::default() },
            icon: None,
            icon_after: false,
            badge: None,
            badge_color: None,
            badge_tooltip: None,
        }
    }

    /// PHP's `icon()`.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// `iconPosition(IconPosition::After)`.
    #[must_use]
    pub fn icon_after(mut self) -> Self {
        self.icon_after = true;
        self
    }

    /// A count or short text beside the label.
    #[must_use]
    pub fn badge(mut self, badge: impl Into<Value>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    /// PHP's `badgeColor()`.
    #[must_use]
    pub fn badge_color(mut self, color: impl Into<String>) -> Self {
        self.badge_color = Some(color.into());
        self
    }

    /// PHP's `badgeTooltip()`.
    #[must_use]
    pub fn badge_tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.badge_tooltip = Some(tooltip.into()).filter(|tooltip| !tooltip.is_empty());
        self
    }

    /// `getOwnQueryStringValue()`: the id, the explicit key, the label's slug or the key's
    /// last segment.
    fn own_query_value(&self, container: &Container) -> String {
        if let Some(explicit) = self.base.id.clone().or_else(|| self.base.key.clone()).filter(|value| !value.is_empty()) {
            return explicit;
        }

        let slug = crate::support::slug(self.base.label.as_deref().unwrap_or_default());

        if slug.is_empty() {
            let key = self.base.key("tab", container);
            key.rsplit('.').next().unwrap_or_default().to_owned()
        } else {
            slug
        }
    }

    fn render(&self, scope: &Scope, container: &Container, query_value: Option<String>) -> Value {
        let icon = self.icon.as_deref().map(crate::icons::resolve);
        let props = vec![
            ("queryValue", json!(query_value)),
            ("icon", json!(icon)),
            ("iconPosition", if icon.is_some() { json!(if self.icon_after { "after" } else { "before" }) } else { Value::Null }),
            ("badge", self.badge.clone().unwrap_or(Value::Null)),
            ("badgeColor", json!(self.badge_color)),
            ("badgeTooltip", json!(self.badge_tooltip)),
        ];

        self.base.render(&Spec { kind: "Tab", kebab: "tab", default_columns: json!({ "default": 1 }) }, scope, container, props)
    }
}

impl Component for Tab {
    fn schema(&self, scope: &Scope) -> Value {
        self.render(scope, &Container::root(), None)
    }

    fn schema_in(&self, scope: &Scope, container: &Container) -> Value {
        self.render(scope, container, None)
    }

    fn children(&self) -> Vec<&dyn Component> {
        self.base.components.iter().map(AsRef::as_ref).collect()
    }

    fn child_state_path(&self) -> Option<&str> {
        self.base.state_path.as_deref()
    }

    fn is_visible(&self, scope: &Scope) -> bool {
        self.base.is_visible(scope)
    }
}
