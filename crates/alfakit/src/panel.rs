//! A panel: its path, brand and resources. An application may have several (`/admin`,
//! `/team`); each registers its own routes with [`Panel::routes`].

use std::marker::PhantomData;
use std::sync::Arc;

use laravel::auth::Authenticatable;
use serde_json::{Value, json};

use crate::resource::Resource;
use crate::scope::PanelUser;
use crate::widgets::{Dashboard, Widget};

/// What a panel shows of a user: implement it for the application's user model.
pub trait HasPanelUser: Authenticatable {
    fn panel_user(&self) -> PanelUser;

    /// The `notifiable_type` of the user's database notifications (Laravel's morph class).
    fn notifiable_type() -> String {
        crate::notifications::database::DEFAULT_NOTIFIABLE_TYPE.to_owned()
    }
}

pub struct Panel<U> {
    pub(crate) id: String,
    pub(crate) path: String,
    pub(crate) brand: String,
    pub(crate) resources: Vec<Arc<dyn Resource>>,
    pub(crate) root_view: String,
    pub(crate) login_url: Option<String>,
    /// The dashboard at the panel's root; without one the root opens the first resource.
    pub(crate) dashboard: Option<Arc<Dashboard>>,
    /// The bell's polling interval when database notifications are on.
    pub(crate) database_notifications: Option<String>,
    user: PhantomData<fn() -> U>,
}

impl<U: HasPanelUser> Panel<U> {
    pub fn new(id: impl Into<String>) -> Self {
        let id = id.into();

        Self {
            path: id.clone(),
            id,
            brand: "AlfaKit".into(),
            resources: Vec::new(),
            root_view: "app".into(),
            login_url: None,
            dashboard: None,
            database_notifications: None,
            user: PhantomData,
        }
    }

    #[must_use]
    pub fn path(mut self, path: impl Into<String>) -> Self {
        self.path = path.into().trim_matches('/').to_owned();
        self
    }

    #[must_use]
    pub fn brand(mut self, brand: impl Into<String>) -> Self {
        self.brand = brand.into();
        self
    }

    #[must_use]
    pub fn resource(mut self, resource: impl Resource) -> Self {
        self.resources.push(Arc::new(resource));
        self
    }

    /// The view the panel's pages render in on a first visit (default `app`): it must load the
    /// frontend entry that calls `createAlfakit()`.
    #[must_use]
    pub fn root_view(mut self, view: impl Into<String>) -> Self {
        self.root_view = view.into();
        self
    }

    /// Where guests sign in (the application's login page).
    #[must_use]
    pub fn login_url(mut self, url: impl Into<String>) -> Self {
        self.login_url = Some(url.into());
        self
    }

    /// The dashboard at the panel's root (`/admin`).
    #[must_use]
    pub fn dashboard(mut self, dashboard: Dashboard) -> Self {
        self.dashboard = Some(Arc::new(dashboard));
        self
    }

    /// Widgets of the dashboard (a default dashboard when none is set).
    #[must_use]
    pub fn widgets(mut self, widgets: Vec<Arc<dyn Widget>>) -> Self {
        let dashboard = self.dashboard.as_deref().cloned().unwrap_or_default().widgets(widgets);
        self.dashboard = Some(Arc::new(dashboard));
        self
    }

    /// Shows the bell with the user's database notifications, refreshed every 30 seconds
    /// (create the table with [`notifications::database::create_table`](crate::notifications::database::create_table)).
    #[must_use]
    pub fn database_notifications(self) -> Self {
        self.database_notifications_polling("30s")
    }

    /// The bell, refreshed at an interval (`30s`, `2m`).
    #[must_use]
    pub fn database_notifications_polling(mut self, interval: impl Into<String>) -> Self {
        self.database_notifications = Some(interval.into());
        self
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn find(&self, slug: &str) -> Option<&Arc<dyn Resource>> {
        self.resources.iter().find(|resource| resource.slug() == slug)
    }

    /// `/admin/…`
    pub fn url(&self, path: &str) -> String {
        let path = path.trim_start_matches('/');

        if path.is_empty() { format!("/{}", self.path) } else { format!("/{}/{path}", self.path) }
    }

    /// The `alfakit` prop: the panel as the renderers read it (`PanelSchema`).
    pub(crate) fn shared(&self, current_url: &str, user: &PanelUser, unread_notifications: Option<u64>) -> Value {
        let current_path = current_url.split('?').next().unwrap_or(current_url);
        let mut groups: Vec<(Option<String>, Vec<Value>)> = Vec::new();
        // Nested resources are reached from their parent's records.
        let mut resources: Vec<&Arc<dyn Resource>> = self.resources.iter().filter(|resource| resource.parent().is_none()).collect();

        if let Some(dashboard) = &self.dashboard {
            let url = self.url("");
            let mut item = json!({ "label": dashboard.title, "icon": dashboard.navigation_icon, "url": url });

            if current_path == url {
                item["active"] = json!(true);
            }

            groups.push((None, vec![item]));
        }

        resources.sort_by_key(|resource| resource.navigation_sort());

        for resource in resources {
            let url = self.url(resource.slug());
            let active = current_path == url || current_path.starts_with(&format!("{url}/"));
            let item = json!({
                "label": crate::support::headline(resource.plural_model_label()),
                "icon": resource.navigation_icon(),
                "url": url,
                "active": active,
            });
            let group = resource.navigation_group().map(str::to_owned);

            match groups.iter_mut().find(|(name, _)| *name == group) {
                Some((_, items)) => items.push(item),
                None => groups.push((group, vec![item])),
            }
        }

        let navigation: Vec<Value> = groups
            .into_iter()
            .map(|(label, items)| {
                let mut group = json!({ "collapsible": true, "items": items });

                if let Some(label) = label {
                    group["label"] = json!(label);
                }

                group
            })
            .collect();

        json!({
            "id": self.id,
            "schemaContract": "1.0",
            "path": self.path,
            "url": current_url,
            "brandName": self.brand,
            "theme": {
                "name": "alfakit", "attribute": "alfakit", "sidebar": "inset", "density": "comfortable", "radius": "0.625rem",
                "design": { "layout": "sidebar", "nav": "soft", "header": "plain", "surfaces": "bordered", "inputs": "outline", "buttons": "rounded", "tables": "lined", "mobile": "drawer" }
            },
            "darkMode": { "enabled": true, "forced": false },
            "sidebarCollapsibleOnDesktop": true,
            "breadcrumbs": true,
            "navigation": navigation,
            "user": { "id": user.key, "name": user.name, "email": user.email, "avatar": user.avatar },
            "userMenu": { "items": [], "logoutUrl": self.url("logout") },
            "endpoints": {
                "action": self.url("_alfakit/actions"),
                "modal": self.url("_alfakit/actions/modal"),
                "tableCell": self.url("_alfakit/table/cell"),
                "tableReorder": self.url("_alfakit/table/reorder"),
                "tableColumns": self.url("_alfakit/table/columns"),
                "schemaValidate": self.url("_alfakit/schema/validate"),
                "logout": self.url("logout"),
                "notifications": self.url("_alfakit/notifications"),
                "notificationsReadAll": self.url("_alfakit/notifications/read-all"),
                "notificationsDestroyAll": self.url("_alfakit/notifications"),
            },
            "databaseNotifications": match (&self.database_notifications, unread_notifications) {
                (Some(interval), Some(unread)) => json!({ "pollingInterval": interval, "unreadCount": unread }),
                _ => Value::Null,
            },
            "auth": { "login": self.login_url.clone().unwrap_or_else(|| self.url("login")), "register": null, "passwordReset": null },
            "flashKey": "alfakitNotifications",
            "localization": {
                "code": "en", "tag": "en", "label": "English", "direction": "ltr", "fallbackLocale": "en",
                "firstDayOfWeek": 0, "currency": "USD", "timezone": "UTC", "switcher": false,
                "switcherPosition": "user-menu", "locales": []
            },
            "csrf": "",
            "translations": {},
        })
    }
}
