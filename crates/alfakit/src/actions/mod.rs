//! Actions: buttons on pages and rows. An action opens a URL, or runs a handler on the server,
//! after an optional confirmation modal.

use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::component::put;
use crate::record::Record;
use crate::scope::Scope;
use crate::source::{BoxFuture, DataSource};

/// What an action's handler receives.
pub struct ActionCall {
    pub scope: Scope,
    pub record: Option<Record>,
    pub data: Map<String, Value>,
    pub source: Arc<dyn DataSource>,
}

/// What happened: a toast to show and where to go next (`None`: back).
#[derive(Default)]
pub struct ActionOutcome {
    pub notification: Option<String>,
    pub redirect: Option<String>,
}

impl ActionOutcome {
    pub fn notify(title: impl Into<String>) -> Self {
        Self { notification: Some(title.into()), redirect: None }
    }

    #[must_use]
    pub fn redirect(mut self, url: impl Into<String>) -> Self {
        self.redirect = Some(url.into());
        self
    }
}

pub type Handler = Arc<dyn Fn(ActionCall) -> BoxFuture<'static, laravel::Result<ActionOutcome>> + Send + Sync>;
type RecordUrl = Arc<dyn Fn(Option<&Record>) -> Option<String> + Send + Sync>;
type RecordCondition = Arc<dyn Fn(Option<&Record>, &Scope) -> bool + Send + Sync>;

/// The confirmation modal of an action.
#[derive(Clone, Default)]
pub struct Modal {
    pub heading: Option<String>,
    pub description: Option<String>,
    pub submit_label: Option<String>,
    pub icon: Option<String>,
}

#[derive(Clone)]
pub struct Action {
    name: String,
    label: Option<String>,
    icon: Option<String>,
    color: Option<String>,
    button: bool,
    url: Option<RecordUrl>,
    modal: Option<Modal>,
    handler: Option<Handler>,
    visible: Option<RecordCondition>,
    key_bindings: Vec<String>,
}

impl Action {
    pub fn make(name: impl Into<String>) -> Self {
        Self { name: name.into(), label: None, icon: None, color: None, button: false, url: None, modal: None, handler: None, visible: None, key_bindings: Vec::new() }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    #[must_use]
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// Shown as a button rather than a link.
    #[must_use]
    pub fn button(mut self) -> Self {
        self.button = true;
        self
    }

    #[must_use]
    pub fn url(mut self, url: impl Into<String>) -> Self {
        let url = url.into();
        self.url = Some(Arc::new(move |_| Some(url.clone())));
        self
    }

    /// A URL per record: `record_url(|record| …)`.
    #[must_use]
    pub fn record_url(mut self, url: impl Fn(Option<&Record>) -> Option<String> + Send + Sync + 'static) -> Self {
        self.url = Some(Arc::new(url));
        self
    }

    /// Asks before running, with the default heading and description.
    #[must_use]
    pub fn requires_confirmation(mut self) -> Self {
        self.modal.get_or_insert_with(Modal::default);
        self
    }

    #[must_use]
    pub fn modal(mut self, modal: Modal) -> Self {
        self.modal = Some(modal);
        self
    }

    pub fn modal_options(&self) -> Option<&Modal> {
        self.modal.as_ref()
    }

    /// Runs on the server: `action(|call| Box::pin(async move { … }))`.
    #[must_use]
    pub fn action(mut self, handler: impl Fn(ActionCall) -> BoxFuture<'static, laravel::Result<ActionOutcome>> + Send + Sync + 'static) -> Self {
        self.handler = Some(Arc::new(handler));
        self
    }

    pub fn handler(&self) -> Option<&Handler> {
        self.handler.as_ref()
    }

    /// Shown only for records (and users) the condition accepts.
    #[must_use]
    pub fn visible_when(mut self, condition: impl Fn(Option<&Record>, &Scope) -> bool + Send + Sync + 'static) -> Self {
        self.visible = Some(Arc::new(condition));
        self
    }

    #[must_use]
    pub fn key_bindings(mut self, bindings: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.key_bindings = bindings.into_iter().map(Into::into).collect();
        self
    }

    pub fn is_visible_for(&self, record: Option<&Record>, scope: &Scope) -> bool {
        self.visible.as_ref().is_none_or(|condition| condition(record, scope))
    }

    pub fn label_text(&self) -> String {
        self.label.clone().unwrap_or_else(|| crate::forms::FieldBase::new(self.name.clone()).label())
    }

    /// The action in the schema contract, for a record (row actions) or none.
    pub fn schema_for(&self, record: Option<&Record>, _scope: &Scope) -> Value {
        let mut object = Map::new();

        object.insert("type".into(), json!("Action"));
        object.insert("name".into(), json!(self.name));
        object.insert("label".into(), json!(self.label_text()));
        put(&mut object, "icon", self.icon.clone());

        if self.icon.is_some() {
            object.insert("iconPosition".into(), json!("before"));
        }

        put(&mut object, "color", self.color.clone());

        if self.button {
            object.insert("variant".into(), json!("button"));
        }

        if let Some(url) = self.url.as_ref().and_then(|url| url(record)) {
            object.insert("url".into(), json!(url));
        }

        put(&mut object, "hasModal", self.modal.is_some());
        put(&mut object, "hasAction", self.handler.is_some());
        put(&mut object, "keyBindings", self.key_bindings.clone());

        if let Some(record) = record {
            object.insert("record".into(), record.key.clone());
        }

        Value::Object(object)
    }

    /// The modal JSON (`ActionModalSchema`) for a record.
    pub fn modal_schema(&self, record: Option<&Record>, title: Option<String>) -> Value {
        let modal = self.modal.clone().unwrap_or_default();
        let label = self.label_text();
        let heading = modal.heading.unwrap_or_else(|| match &title {
            Some(title) => format!("{label} {title}"),
            None => label.clone(),
        });

        let mut object = json!({
            "name": self.name,
            "heading": heading,
            "description": modal.description.unwrap_or_else(|| "Are you sure you would like to do this?".into()),
            "width": "sm",
            "autofocus": true,
            "closeByClickingAway": true,
            "closeByEscaping": true,
            "closeButton": true,
            "submitLabel": modal.submit_label.unwrap_or_else(|| label.clone()),
            "cancelLabel": "Cancel",
            "requiresConfirmation": true,
        });

        if let Some(icon) = modal.icon.or_else(|| self.icon.clone()) {
            object["icon"] = json!(icon);
        }

        if let Some(color) = &self.color {
            object["iconColor"] = json!(color);
            object["submitColor"] = json!(color);
        }

        if let Some(record) = record {
            object["record"] = record.key.clone();
        }

        object
    }
}

/// Opens the resource's create page.
pub fn create_action(model_label: &str, url: impl Into<String>) -> Action {
    Action::make("create").label(format!("New {model_label}")).color("primary").button().url(url)
}

/// Opens a record's edit page.
pub fn edit_action(url: impl Fn(&Record) -> String + Send + Sync + 'static) -> Action {
    Action::make("edit")
        .label("Edit")
        .icon("pencil")
        .color("primary")
        .record_url(move |record| record.map(&url))
}

/// Deletes a record after a confirmation.
pub fn delete_action() -> Action {
    Action::make("delete")
        .label("Delete")
        .icon("trash-2")
        .color("danger")
        .requires_confirmation()
        .action(|call| {
            Box::pin(async move {
                let record = call.record.ok_or_else(|| laravel::abort(404))?;

                call.source.delete(record.key).await?;

                Ok(ActionOutcome::notify("Deleted"))
            })
        })
}
