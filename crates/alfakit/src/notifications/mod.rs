//! Notifications: the toasts an action (or any request) flashes to the next page, and the
//! database notifications the panel's bell lists.
//!
//! ```no_run
//! use alfakit::HasPanelUser;
//! use alfakit::actions::ActionCall;
//! use alfakit::notifications::{Notification, NotificationAction};
//!
//! // In an action handler: shown as a toast on the page the browser lands on.
//! fn saved(call: &ActionCall) {
//!     call.notify(Notification::make().title("Saved").success());
//! }
//!
//! // From anywhere in the application: stored for the user's bell.
//! async fn invoice_paid(user: &impl HasPanelUser) -> laravel::Result<()> {
//!     Notification::make()
//!         .title("Invoice paid")
//!         .actions([NotificationAction::make("view").url("/admin/invoices/42")])
//!         .send_to_database(user.panel_user().key)
//!         .await?;
//!     Ok(())
//! }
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

    /// Replaces the id.
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }

    /// The id.
    pub fn get_id(&self) -> &str {
        &self.id
    }

    /// The title.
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

    /// `success`, `warning`, `danger`, `info` or any colour: the icon colour follows it.
    pub fn status(mut self, status: impl Into<String>) -> Self {
        self.status = Some(status.into());
        self
    }

    /// An icon (a Lucide name or an alias).
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// The icon's colour (default: the status).
    pub fn icon_color(mut self, color: impl Into<String>) -> Self {
        self.icon_color = Some(color.into());
        self
    }

    /// The colour.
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

    /// How long the toast stays, in seconds.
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

    /// The title.
    pub fn get_title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// The status.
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

/// Tags kept in HTML another package stored (all without attributes, but a safe `href`).
const ALLOWED_TAGS: &[&str] = &["a", "b", "br", "code", "em", "i", "li", "ol", "p", "pre", "s", "small", "span", "strong", "u", "ul"];

/// Elements removed with their content.
const REMOVED_ELEMENTS: &[&str] = &["script", "style", "iframe", "object", "embed", "template", "textarea", "title", "noscript"];

/// HTML another package stored, made safe to show: elements that run or hide content are
/// removed with their content, other tags are rebuilt from an allowlist without attributes
/// (links keep a safe `href`), and anything else is dropped.
fn sanitize_html(html: &str) -> String {
    let mut text = html.to_owned();

    for tag in REMOVED_ELEMENTS {
        loop {
            // ASCII lowercasing keeps byte offsets the same as the original's.
            let lower = text.to_ascii_lowercase();
            let Some(start) = lower.find(&format!("<{tag}")) else { break };
            let close = format!("</{tag}");
            let end = match lower[start..].find(&close) {
                Some(offset) => lower[start + offset..].find('>').map_or(text.len(), |end| start + offset + end + 1),
                None => text.len(),
            };

            text.replace_range(start..end, "");
        }
    }

    let mut cleaned = String::with_capacity(text.len());
    let mut rest = text.as_str();

    while let Some(start) = rest.find('<') {
        cleaned.push_str(&rest[..start]);
        let after = &rest[start + 1..];

        let Some(end) = after.find('>') else {
            cleaned.push_str(&escape_html(&rest[start..]));
            rest = "";
            break;
        };

        cleaned.push_str(&clean_tag(&after[..end]));
        rest = &after[end + 1..];
    }

    cleaned.push_str(rest);
    cleaned
}

/// A tag rebuilt from the allowlist: `<b>`, `</b>`, `<a href="…">`, or nothing.
fn clean_tag(inner: &str) -> String {
    let closing = inner.starts_with('/');
    let body = inner.trim_start_matches('/');
    let name: String = body.chars().take_while(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();

    if !ALLOWED_TAGS.contains(&name.as_str()) {
        return String::new();
    }

    if closing {
        return format!("</{name}>");
    }

    if name == "a"
        && let Some(href) = attribute(&body[name.len()..], "href").as_deref().and_then(crate::actions::text::sanitize_url)
    {
        return format!("<a href=\"{}\">", escape_html(&href));
    }

    format!("<{name}>")
}

/// An attribute's value in a tag's attributes (`href="/x"`, `href='/x'`, `href=/x`).
fn attribute(attributes: &str, name: &str) -> Option<String> {
    let lower = attributes.to_ascii_lowercase();
    let mut search = 0;

    while let Some(found) = lower[search..].find(name) {
        let start = search + found;
        let before = lower[..start].chars().last();
        let after = lower[start + name.len()..].trim_start();

        if before.is_none_or(|character| character.is_ascii_whitespace() || character == '/') && after.starts_with('=') {
            let value = attributes[attributes.len() - after.len() + 1..].trim_start();

            return Some(match value.chars().next() {
                Some(quote @ ('"' | '\'')) => value[1..].split(quote).next().unwrap_or_default().to_owned(),
                _ => value.split(|character: char| character.is_ascii_whitespace()).next().unwrap_or_default().to_owned(),
            });
        }

        search = start + name.len();
    }

    None
}

/// The notifications one request sends, in order. Cloning shares the list, so handlers and
/// hooks running for one action add to the same toasts.
#[derive(Clone, Default, Debug)]
pub struct Notifications {
    sent: Arc<Mutex<Vec<Value>>>,
}

impl Notifications {
    /// No toasts yet.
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

#[cfg(test)]
mod tests {
    use super::sanitize_html;

    #[test]
    fn foreign_html_is_rebuilt_from_an_allowlist() {
        assert_eq!(sanitize_html("<script>x</script><b>ok</b>"), "<b>ok</b>");
        assert_eq!(sanitize_html("<svg/onload=alert(1)>hi"), "hi");
        assert_eq!(sanitize_html("<img src=x onerror=alert(1)>"), "");
        assert_eq!(sanitize_html("<b/onclick=alert(1)>x</b>"), "<b>x</b>");
        assert_eq!(sanitize_html("<a href=\"javascript:alert(1)\">x</a>"), "<a>x</a>");
        assert_eq!(sanitize_html("<a href='/posts?a=1&b=2' onclick=x>x</a>"), "<a href=\"/posts?a=1&amp;b=2\">x</a>");
        assert_eq!(sanitize_html("<a href=\"java&#115;cript:alert(1)\">x</a>"), "<a>x</a>");
    }

    #[test]
    fn non_ascii_text_does_not_break_offsets() {
        assert_eq!(sanitize_html("İİİ<script>alert(1)</script>ok"), "İİİok");
        assert_eq!(sanitize_html("<SCRIPT>x</SCRIPT>ß"), "ß");
    }
}
