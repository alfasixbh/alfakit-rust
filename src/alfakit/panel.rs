//! The panel: its path, brand and resources, and the `alfakit` prop every page shares.

use std::sync::OnceLock;

use serde_json::{Value, json};

use super::Resource;

pub struct Panel {
    pub id: &'static str,
    pub path: &'static str,
    pub brand: &'static str,
    pub resources: Vec<Box<dyn Resource>>,
}

impl Panel {
    pub fn new(id: &'static str) -> Self {
        Self { id, path: id, brand: "AlfaKit", resources: Vec::new() }
    }

    pub fn path(mut self, path: &'static str) -> Self {
        self.path = path;
        self
    }

    pub fn brand(mut self, brand: &'static str) -> Self {
        self.brand = brand;
        self
    }

    pub fn resource(mut self, resource: impl Resource) -> Self {
        self.resources.push(Box::new(resource));
        self
    }

    pub fn find(&self, slug: &str) -> Option<&dyn Resource> {
        self.resources.iter().find(|resource| resource.slug() == slug).map(|resource| resource.as_ref())
    }

    /// `/admin/…`
    pub fn url(&self, path: &str) -> String {
        let path = path.trim_start_matches('/');

        if path.is_empty() { format!("/{}", self.path) } else { format!("/{}/{path}", self.path) }
    }

    /// The `alfakit` prop: the panel as `@alfakit/react` reads it (`PanelSchema`).
    pub fn shared(&self, current_url: &str, user: &crate::models::User) -> Value {
        let items: Vec<Value> = self
            .resources
            .iter()
            .map(|resource| {
                let url = self.url(resource.slug());
                let active = current_url == url || current_url.starts_with(&format!("{url}/")) || current_url.starts_with(&format!("{url}?"));

                json!({
                    "label": super::headline(resource.plural_model_label()),
                    "icon": resource.icon(),
                    "url": url,
                    "active": active,
                })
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
            "navigation": [{ "collapsible": true, "items": items }],
            "user": { "id": user.id, "name": user.name, "email": user.email, "avatar": null },
            "userMenu": { "items": [], "logoutUrl": self.url("logout") },
            "endpoints": {
                "action": self.url("_alfakit/actions"),
                "modal": self.url("_alfakit/actions/modal"),
                "logout": self.url("logout"),
                // Not served: @alfakit/react 0.2.12 re-renders forever when these are missing
                // (fixed in the AlfaKit repo, not released yet). The bell stays hidden without
                // `databaseNotifications`, so nothing calls them.
                "notifications": self.url("_alfakit/notifications"),
                "notificationsReadAll": self.url("_alfakit/notifications/read-all"),
                "notificationsDestroyAll": self.url("_alfakit/notifications/destroy-all"),
            },
            "auth": { "login": self.url("login"), "register": null, "passwordReset": null },
            "flashKey": "alfakitNotifications",
            "localization": {
                "code": "en", "tag": "en", "label": "English", "direction": "ltr", "fallbackLocale": "en",
                "firstDayOfWeek": 0, "currency": "USD", "timezone": "UTC", "switcher": false,
                "switcherPosition": "user-menu", "locales": []
            },
            "csrf": "",
            // Every renderer string has an English default in the client.
            "translations": {},
        })
    }
}

static PANEL: OnceLock<Panel> = OnceLock::new();

/// Registers the application's panel (once, at boot).
pub fn register(panel: Panel) {
    let _ = PANEL.set(panel);
}

/// The registered panel.
///
/// # Panics
///
/// Panics when no panel was registered.
pub fn current() -> &'static Panel {
    PANEL.get().expect("register an AlfaKit panel with alfakit::register() at boot")
}
