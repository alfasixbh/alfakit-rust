//! What a schema is built for: the panel, the signed-in user, the page's operation and record,
//! and the form state. Schemas are built per request from a [`Scope`], so most settings are
//! plain values computed in the builder; only what runs per row or later (cell formatting,
//! row-action visibility, option search, action handlers) is stored as a callback.

use std::sync::Arc;

use serde_json::{Map, Value};

use crate::format::Formatting;
use crate::i18n::Translator;
use crate::record::Record;

/// The operation of a form page or modal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Create,
    Edit,
    View,
}

impl Operation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Edit => "edit",
            Self::View => "view",
        }
    }
}

/// The signed-in user as a panel shows it (name, email, avatar) and identifies it (key).
#[derive(Clone, Debug, Default)]
pub struct PanelUser {
    pub key: Value,
    pub name: String,
    pub email: String,
    pub avatar: Option<String>,
}

/// The context a schema is built and evaluated in.
#[derive(Clone, Debug)]
pub struct Scope {
    pub panel: Arc<str>,
    pub user: PanelUser,
    pub operation: Option<Operation>,
    pub record: Option<Record>,
    /// The form's current state (what the user typed), keyed by state path.
    pub state: Map<String, Value>,
    /// The locale, currency and timezones values are shown in.
    pub formatting: Arc<Formatting>,
    /// The request's language: translate server strings with [`Scope::t`].
    pub translator: Translator,
}

impl Scope {
    pub fn new(panel: impl Into<Arc<str>>, user: PanelUser) -> Self {
        Self { panel: panel.into(), user, operation: None, record: None, state: Map::new(), formatting: Arc::default(), translator: Translator::default() }
    }

    #[must_use]
    pub fn with_translator(mut self, translator: Translator) -> Self {
        self.translator = translator;
        self
    }

    /// A string in the request's language: `scope.t("auth.login.title")` (see [`crate::i18n`]).
    pub fn t(&self, key: &str) -> String {
        self.translator.t(key, &[])
    }

    /// A string with `:placeholders` replaced: `scope.t_with("panel.resources.create.title", &[("label", "post")])`.
    pub fn t_with(&self, key: &str, replace: &[(&str, &str)]) -> String {
        self.translator.t(key, replace)
    }

    /// A plural line for `count` (`:count` is replaced too): `scope.choice("tables.records", 2, &[])`.
    pub fn choice(&self, key: &str, count: i64, replace: &[(&str, &str)]) -> String {
        self.translator.choice(key, count, replace)
    }

    #[must_use]
    pub fn with_operation(mut self, operation: Operation) -> Self {
        self.operation = Some(operation);
        self
    }

    #[must_use]
    pub fn with_record(mut self, record: Record) -> Self {
        self.record = Some(record);
        self
    }

    /// Shows values in another locale, currency or timezone.
    #[must_use]
    pub fn with_formatting(mut self, formatting: Formatting) -> Self {
        self.formatting = Arc::new(formatting);
        self
    }

    #[must_use]
    pub fn with_state(mut self, state: Map<String, Value>) -> Self {
        self.state = state;
        self
    }

    /// A value of the form state by dotted path (`$get` in PHP).
    pub fn get(&self, path: &str) -> Option<&Value> {
        let mut parts = path.split('.');
        let mut current = self.state.get(parts.next()?)?;

        for part in parts {
            current = match current {
                Value::Object(object) => object.get(part)?,
                Value::Array(items) => items.get(part.parse::<usize>().ok()?)?,
                _ => return None,
            };
        }

        Some(current)
    }
}
