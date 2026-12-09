//! A button in a notification: opens a URL, marks the notification read or unread, closes the
//! toast or dispatches a browser event.

use serde_json::{Map, Value, json};

use crate::actions::text::{headline, resolve_icon, sanitize_url};
use crate::component::put;

/// A notification's button (`Notifications\Actions\Action`).
#[derive(Clone, Debug)]
pub struct NotificationAction {
    name: String,
    label: Option<String>,
    url: Option<String>,
    open_url_in_new_tab: bool,
    mark_as_read: bool,
    mark_as_unread: bool,
    close: bool,
    color: Option<String>,
    icon: Option<String>,
    size: Option<String>,
    variant: Option<String>,
    dispatch: Option<Value>,
}

impl NotificationAction {
    /// A button named `name` (its label is made from it: `view_post` → `View Post`).
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            label: None,
            url: None,
            open_url_in_new_tab: false,
            mark_as_read: false,
            mark_as_unread: false,
            close: false,
            color: None,
            icon: None,
            size: None,
            variant: None,
            dispatch: None,
        }
    }

    /// A button with an action's name, label, URL, colour and icon (`fromAction()`).
    pub fn from_action(action: &crate::actions::Action) -> Self {
        let mut button = Self::make(action.name()).label(action.label_text());
        button.url = action.static_url();
        button.open_url_in_new_tab = action.opens_url_in_new_tab();
        button.color = action.get_color().map(str::to_owned);
        button.icon = action.get_icon();
        button
    }

    /// The label.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Opens a URL (unsafe ones are dropped).
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    /// Opens the URL in a new tab.
    pub fn open_url_in_new_tab(mut self) -> Self {
        self.open_url_in_new_tab = true;
        self
    }

    /// Clicking marks the notification read.
    pub fn mark_as_read(mut self) -> Self {
        self.mark_as_read = true;
        self
    }

    /// Clicking marks the notification unread.
    pub fn mark_as_unread(mut self) -> Self {
        self.mark_as_unread = true;
        self
    }

    /// Clicking closes the toast.
    pub fn close(mut self) -> Self {
        self.close = true;
        self
    }

    /// The colour.
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// An icon (a Lucide name or an alias).
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// `sm`, `md`, `lg`…
    pub fn size(mut self, size: impl Into<String>) -> Self {
        self.size = Some(size.into());
        self
    }

    /// Shown as a button.
    pub fn button(mut self) -> Self {
        self.variant = Some("button".into());
        self
    }

    /// Shown as a link.
    pub fn link(mut self) -> Self {
        self.variant = Some("link".into());
        self
    }

    /// Clicking dispatches a browser event with data.
    pub fn dispatch(mut self, event: impl Into<String>, data: Value) -> Self {
        self.dispatch = Some(json!({ "event": event.into(), "data": data }));
        self
    }

    /// The button as the renderers read it.
    pub fn to_array(&self) -> Value {
        let mut object = Map::new();

        object.insert("name".into(), json!(self.name));
        object.insert("label".into(), json!(self.label.clone().unwrap_or_else(|| headline(&self.name))));
        put(&mut object, "url", self.url.as_deref().and_then(sanitize_url));
        put(&mut object, "openUrlInNewTab", self.open_url_in_new_tab);
        put(&mut object, "markAsRead", self.mark_as_read);
        put(&mut object, "markAsUnread", self.mark_as_unread);
        put(&mut object, "close", self.close);
        put(&mut object, "color", self.color.clone());
        put(&mut object, "icon", self.icon.as_deref().map(resolve_icon));
        put(&mut object, "size", self.size.clone());
        object.insert("variant".into(), json!(self.variant.clone().unwrap_or_else(|| "link".into())));

        if let Some(dispatch) = &self.dispatch {
            object.insert("dispatch".into(), dispatch.clone());
        }

        Value::Object(object)
    }

    /// A button read back from stored JSON; values of the wrong type are left out.
    pub fn from_array(data: &Value) -> Self {
        let text = |key: &str| data.get(key).and_then(Value::as_str).map(str::to_owned);
        let flag = |key: &str| data.get(key).is_some_and(|value| value.as_bool().unwrap_or(value.as_i64().is_some_and(|number| number != 0)));
        let mut action = Self::make(text("name").unwrap_or_else(|| "action".into()));

        action.label = text("label");
        action.url = text("url");
        action.open_url_in_new_tab = flag("openUrlInNewTab");
        action.mark_as_read = flag("markAsRead");
        action.mark_as_unread = flag("markAsUnread");
        action.close = flag("close");
        action.color = text("color");
        action.icon = text("icon");
        action.size = text("size").filter(|size| ["xs", "sm", "md", "lg", "xl"].contains(&size.as_str()));
        action.variant = text("variant").filter(|variant| ["button", "link", "ghost", "outline", "icon-button", "badge"].contains(&variant.as_str()));
        action.dispatch = data.get("dispatch").filter(|dispatch| dispatch.is_object()).cloned();

        action
    }
}
