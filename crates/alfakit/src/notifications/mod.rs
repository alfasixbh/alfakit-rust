//! Notifications: the toasts an action (or any request) flashes to the next page, and the
//! database notifications the panel's bell lists.
//!
//! ```ignore
//! use alfakit::notifications::{Notification, NotificationAction};
//!
//! // In an action handler: shown as a toast on the page the browser lands on.
//! call.notify(Notification::make().title("Saved").success());
//!
//! // From anywhere in the application: stored for the user's bell.
//! Notification::make()
//!     .title("Invoice paid")
//!     .actions([NotificationAction::make("view").url("/admin/invoices/42")])
//!     .send_to_database(&user.panel_user().key)
//!     .await?;
//! ```
//!
//! The JSON is the PHP package's (`Notification::toArray()`), so the renderers' toasts and
//! bell read both alike.

mod action;
pub mod database;

use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};

pub use action::NotificationAction;

use crate::actions::text::{escape_html, resolve_icon};
use crate::component::put;

/// The flash key the renderers read toasts from (`Notification::FLASH_KEY`).
pub const FLASH_KEY: &str = "alfakitNotifications";

/// The default time a toast stays, in milliseconds.
const DEFAULT_DURATION: u64 = 6000;

/// How long a toast stays: milliseconds, or until closed.
#[derive(Clone, Debug, PartialEq)]
pub enum Duration {
    /// Milliseconds.
    Millis(u64),
    /// Until the user closes it.
    Persistent,
}

impl Duration {
    fn to_json(&self) -> Value {
        match self {
            Self::Millis(millis) => json!(millis),
            Self::Persistent => json!("persistent"),
        }
    }
}

/// A notification: a toast now, or a row in the user's bell later.
#[derive(Clone, Debug)]
pub struct Notification {
    id: String,
    title: Option<String>,
    /// HTML: plain text is escaped when it is set.
    body: Option<String>,
    status: Option<String>,
    icon: Option<String>,
    icon_color: Option<String>,
    color: Option<String>,
    duration: Option<Duration>,
    actions: Vec<NotificationAction>,
    view: Option<String>,
    view_data: Map<String, Value>,
    date: Option<String>,
    undo: Option<Value>,
}

impl Notification {
    /// A notification with a fresh UUID.
    pub fn make() -> Self {
        Self::with_id(laravel::str::uuid().to_string())
    }

    /// A notification with the given id (`Notification::make('n-1')`).
    pub fn with_id(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: None,
            body: None,
            status: None,
            icon: None,
            icon_color: None,
            color: None,
            duration: Some(Duration::Millis(DEFAULT_DURATION)),
            actions: Vec::new(),
            view: None,
            view_data: Map::new(),
            date: None,
            undo: None,
        }
    }

    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }

    pub fn get_id(&self) -> &str {
        &self.id
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Plain text, escaped before it is shown as HTML.
    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = Some(escape_html(&body.into()));
        self
    }

    /// Trusted HTML, shown as is (`body(new HtmlString(…))`).
    pub fn body_html(mut self, html: impl Into<String>) -> Self {
        self.body = Some(html.into());
        self
    }

    pub fn status(mut self, status: impl Into<String>) -> Self {
        self.status = Some(status.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn icon_color(mut self, color: impl Into<String>) -> Self {
        self.icon_color = Some(color.into());
        self
    }

    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// Green, with a check icon.
    pub fn success(self) -> Self {
        self.status("success").icon("alfakit::notifications.success")
    }

    /// Amber, with a warning icon.
    pub fn warning(self) -> Self {
        self.status("warning").icon("alfakit::notifications.warning")
    }

    /// Red, with a cross icon.
    pub fn danger(self) -> Self {
        self.status("danger").icon("alfakit::notifications.danger")
    }

    /// Blue, with an info icon.
    pub fn info(self) -> Self {
        self.status("info").icon("alfakit::notifications.info")
    }

    /// How long the toast stays, in milliseconds.
    pub fn duration(mut self, millis: u64) -> Self {
        self.duration = Some(Duration::Millis(millis));
        self
    }

    pub fn seconds(self, seconds: u64) -> Self {
        self.duration(seconds * 1000)
    }

    /// Stays until the user closes it.
    pub fn persistent(mut self) -> Self {
        self.duration = Some(Duration::Persistent);
        self
    }

    /// Buttons under the text.
    pub fn actions(mut self, actions: impl IntoIterator<Item = NotificationAction>) -> Self {
        self.actions = actions.into_iter().collect();
        self
    }

    /// A frontend component (registered with `createAlfakit({ components })`) renders the toast.
    pub fn view(mut self, component: impl Into<String>, data: Map<String, Value>) -> Self {
        self.view = Some(component.into());
        self.view_data = data;
        self
    }

    /// When it happened, ISO 8601 (database notifications get their row's time).
    pub fn date(mut self, date: impl Into<String>) -> Self {
        self.date = Some(date.into());
        self
    }

    /// The toast's "Undo" button: `{token, seconds, url}`.
    pub fn undo(mut self, undo: Value) -> Self {
        self.undo = Some(undo);
        self
    }

    pub fn get_title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    pub fn get_status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    /// The notification as the renderers read it (`Notification::toArray()`).
    pub fn to_array(&self) -> Value {
        let mut object = Map::new();

        object.insert("id".into(), json!(self.id));
        put(&mut object, "title", self.title.clone());
        put(&mut object, "body", self.body.clone());
        put(&mut object, "status", self.status.clone());
        put(&mut object, "icon", self.icon.as_deref().map(resolve_icon));
        put(&mut object, "iconColor", self.icon_color.clone().or_else(|| self.status.clone()));
        put(&mut object, "color", self.color.clone());

        if let Some(duration) = &self.duration {
            object.insert("duration".into(), duration.to_json());
        }

        put(&mut object, "actions", self.actions.iter().map(NotificationAction::to_array).collect::<Vec<_>>());
        put(&mut object, "view", self.view.clone());
        put(&mut object, "viewData", Value::Object(self.view_data.clone()));
        put(&mut object, "date", self.date.clone());

        if let Some(undo) = &self.undo {
            object.insert("undo".into(), undo.clone());
        }

        object.insert("format".into(), json!("alfakit"));

        Value::Object(object)
    }

    /// A notification read back from stored JSON (a database row's `data`). Values of the
    /// wrong type are left out; bodies another package stored are sanitised, since they may
    /// hold raw user text.
    pub fn from_array(data: &Value) -> Self {
        let text = |key: &str| match data.get(key) {
            Some(Value::String(text)) => Some(text.clone()),
            Some(Value::Number(number)) => Some(number.to_string()),
            Some(Value::Bool(flag)) => Some(if *flag { "1".into() } else { String::new() }),
            _ => None,
        };

        let mut notification = Self::with_id(text("id").unwrap_or_else(|| laravel::str::uuid().to_string()));
        notification.title = text("title");
        notification.body = match data.get("body") {
            Some(Value::String(body)) if data.get("format").and_then(Value::as_str) == Some("alfakit") => Some(body.clone()),
            Some(Value::String(body)) => Some(sanitize_html(body)),
            _ => None,
        };
        notification.status = text("status");
        notification.icon = text("icon");
        notification.icon_color = text("iconColor");
        notification.color = text("color");
        notification.duration = match data.get("duration") {
            Some(Value::Number(number)) => number.as_u64().map(Duration::Millis),
            Some(Value::String(text)) if text == "persistent" => Some(Duration::Persistent),
            _ => None,
        };
        notification.date = data.get("date").and_then(Value::as_str).map(str::to_owned);
        notification.view = text("view");
        notification.view_data = data.get("viewData").and_then(Value::as_object).cloned().unwrap_or_default();
        notification.actions = data
            .get("actions")
            .and_then(Value::as_array)
            .map(|actions| actions.iter().filter(|action| action.is_object()).map(NotificationAction::from_array).collect())
            .unwrap_or_default();

        notification
    }
}

/// Removes what could run script from HTML another package stored: `<script>` and `<style>`
/// elements, event handler attributes and `javascript:` links.
fn sanitize_html(html: &str) -> String {
    let mut output = html.to_owned();

    for tag in ["script", "style", "iframe", "object", "embed"] {
        loop {
            let lower = output.to_lowercase();
            let Some(start) = lower.find(&format!("<{tag}")) else { break };
            let close = format!("</{tag}>");
            let end = lower[start..].find(&close).map_or_else(|| lower[start..].find('>').map_or(output.len(), |end| start + end + 1), |end| start + end + close.len());

            output.replace_range(start..end, "");
        }
    }

    let mut cleaned = String::with_capacity(output.len());
    let mut rest = output.as_str();

    while let Some(start) = rest.find('<') {
        cleaned.push_str(&rest[..start]);
        let Some(end) = rest[start..].find('>') else {
            cleaned.push_str(&escape_html(&rest[start..]));
            rest = "";
            break;
        };
        cleaned.push_str(&clean_tag(&rest[start..start + end + 1]));
        rest = &rest[start + end + 1..];
    }

    cleaned.push_str(rest);
    cleaned
}

/// A tag without `on*` attributes and with unsafe URLs removed.
fn clean_tag(tag: &str) -> String {
    let inner = &tag[1..tag.len() - 1];
    let mut parts = inner.split_whitespace();
    let Some(name) = parts.next() else { return String::new() };
    let mut kept = vec![name.to_owned()];

    for attribute in parts {
        let lower = attribute.to_lowercase();
        let (key, value) = lower.split_once('=').unwrap_or((lower.as_str(), ""));

        if key.starts_with("on") || key == "style" {
            continue;
        }

        if ["href", "src", "action"].contains(&key) && crate::actions::text::sanitize_url(value.trim_matches(['"', '\''])).is_none() {
            continue;
        }

        kept.push(attribute.to_owned());
    }

    format!("<{}>", kept.join(" "))
}

/// The notifications one request sends, in order. Cloning shares the list, so handlers and
/// hooks running for one action add to the same toasts.
#[derive(Clone, Default, Debug)]
pub struct Notifications {
    sent: Arc<Mutex<Vec<Value>>>,
}

impl Notifications {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a toast.
    pub fn send(&self, notification: Notification) {
        if let Ok(mut sent) = self.sent.lock() {
            sent.push(notification.to_array());
        }
    }

    /// How many were sent so far.
    pub fn count(&self) -> usize {
        self.sent.lock().map(|sent| sent.len()).unwrap_or_default()
    }

    /// Every toast sent, as the renderers read them.
    pub fn all(&self) -> Vec<Value> {
        self.sent.lock().map(|sent| sent.clone()).unwrap_or_default()
    }

    /// Takes every toast sent, leaving none.
    pub fn take(&self) -> Vec<Value> {
        self.sent.lock().map(|mut sent| std::mem::take(&mut *sent)).unwrap_or_default()
    }

    /// Flashes the toasts to the next Inertia page (`alfakitNotifications`).
    pub fn flash(&self, inertia: &laravel::inertia::Inertia) {
        let sent = self.take();

        if !sent.is_empty() {
            inertia.flash(FLASH_KEY, Value::Array(sent));
        }
    }
}
