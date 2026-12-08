//! What every field shares: label, help, required, disabled, visibility, column span, default,
//! `live()`, extra rules. Field types embed a [`FieldBase`] and get its builder methods from
//! [`field_methods!`].

use std::sync::Arc;

use laravel::validation::Rule;
use serde_json::{Map, Value, json};

use crate::component::put;
use crate::scope::Scope;
use crate::validation::FieldRules;

pub type Condition = Arc<dyn Fn(&Scope) -> bool + Send + Sync>;

/// `bool` or a condition on the scope (`->required(fn (Get $get) => …)` in PHP).
#[derive(Clone)]
pub enum Flag {
    Fixed(bool),
    When(Condition),
}

impl Flag {
    pub fn get(&self, scope: &Scope) -> bool {
        match self {
            Self::Fixed(flag) => *flag,
            Self::When(condition) => condition(scope),
        }
    }
}

impl Default for Flag {
    fn default() -> Self {
        Self::Fixed(false)
    }
}

impl From<bool> for Flag {
    fn from(flag: bool) -> Self {
        Self::Fixed(flag)
    }
}

impl<F: Fn(&Scope) -> bool + Send + Sync + 'static> From<F> for Flag {
    fn from(condition: F) -> Self {
        Self::When(Arc::new(condition))
    }
}

#[derive(Clone, Default)]
pub struct FieldBase {
    pub name: String,
    pub label: Option<String>,
    pub helper_text: Option<String>,
    pub hint: Option<String>,
    pub placeholder: Option<String>,
    pub required: Flag,
    pub disabled: Flag,
    pub hidden: Flag,
    pub column_span: Option<Value>,
    pub default: Option<Value>,
    pub live: bool,
    pub live_on_blur: bool,
    pub live_debounce: Option<u64>,
    pub dehydrated: bool,
    pub autofocus: bool,
    pub extra_rules: Vec<Arc<dyn Fn() -> Rule + Send + Sync>>,
}

impl FieldBase {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), dehydrated: true, ..Self::default() }
    }

    /// The label, or one made from the name: `is_featured` → `Is featured`.
    pub fn label(&self) -> String {
        self.label.clone().unwrap_or_else(|| headline_from_name(&self.name))
    }

    /// The keys every field has, in the contract's order.
    pub fn schema(&self, kind: &str, scope: &Scope) -> Map<String, Value> {
        let mut object = Map::new();

        object.insert("type".into(), json!(kind));
        object.insert("key".into(), json!(self.name));
        object.insert("label".into(), json!(self.label()));
        put(&mut object, "helperText", self.helper_text.clone());
        put(&mut object, "hint", self.hint.clone());
        put(&mut object, "placeholder", self.placeholder.clone());
        put(&mut object, "columnSpan", self.column_span.clone());
        put(&mut object, "autofocus", self.autofocus);
        object.insert("name".into(), json!(self.name));
        object.insert("statePath".into(), json!(self.name));
        put(&mut object, "required", self.required.get(scope));
        put(&mut object, "disabled", self.disabled.get(scope));

        if self.live || self.live_on_blur {
            let mut live = Map::new();
            put(&mut live, "onBlur", self.live_on_blur);
            put(&mut live, "debounce", self.live_debounce);
            object.insert("live".into(), if live.is_empty() { json!(true) } else { Value::Object(live) });
        }

        object
    }

    /// `required` and the extra rules; field types add their own.
    pub fn rules(&self, scope: &Scope) -> FieldRules {
        let mut rules = FieldRules { label: Some(self.label()), nullable: true, ..FieldRules::default() };

        if self.required.get(scope) {
            rules.push(Rule::required());
        }

        for rule in &self.extra_rules {
            rules.push(rule());
        }

        rules
    }
}

pub(crate) fn headline_from_name(name: &str) -> String {
    let last = name.rsplit('.').next().unwrap_or(name);
    let spaced = last.replace(['_', '-'], " ");
    let mut characters = spaced.trim().chars();

    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => String::new(),
    }
}

/// The builder methods every field type has, on a struct with a `base: FieldBase`.
#[macro_export]
macro_rules! field_methods {
    ($type:ty) => {
        impl $type {
            #[must_use]
            pub fn label(mut self, label: impl Into<String>) -> Self {
                self.base.label = Some(label.into());
                self
            }

            #[must_use]
            pub fn helper_text(mut self, text: impl Into<String>) -> Self {
                self.base.helper_text = Some(text.into());
                self
            }

            #[must_use]
            pub fn hint(mut self, text: impl Into<String>) -> Self {
                self.base.hint = Some(text.into());
                self
            }

            #[must_use]
            pub fn placeholder(mut self, text: impl Into<String>) -> Self {
                self.base.placeholder = Some(text.into());
                self
            }

            /// `required()` or `required_when(|scope| …)`.
            #[must_use]
            pub fn required(mut self) -> Self {
                self.base.required = true.into();
                self
            }

            #[must_use]
            pub fn required_when(mut self, condition: impl Fn(&$crate::Scope) -> bool + Send + Sync + 'static) -> Self {
                self.base.required = condition.into();
                self
            }

            #[must_use]
            pub fn disabled(mut self) -> Self {
                self.base.disabled = true.into();
                self
            }

            #[must_use]
            pub fn disabled_when(mut self, condition: impl Fn(&$crate::Scope) -> bool + Send + Sync + 'static) -> Self {
                self.base.disabled = condition.into();
                self
            }

            #[must_use]
            pub fn hidden(mut self) -> Self {
                self.base.hidden = true.into();
                self
            }

            #[must_use]
            pub fn hidden_when(mut self, condition: impl Fn(&$crate::Scope) -> bool + Send + Sync + 'static) -> Self {
                self.base.hidden = condition.into();
                self
            }

            #[must_use]
            pub fn visible_when(mut self, condition: impl Fn(&$crate::Scope) -> bool + Send + Sync + 'static) -> Self {
                self.base.hidden = (move |scope: &$crate::Scope| !condition(scope)).into();
                self
            }

            /// A span (`2`, `"full"`) or spans per breakpoint (`json!({"default": 1, "lg": 2})`).
            #[must_use]
            pub fn column_span(mut self, span: impl Into<serde_json::Value>) -> Self {
                self.base.column_span = Some(span.into());
                self
            }

            #[must_use]
            pub fn default(mut self, value: impl Into<serde_json::Value>) -> Self {
                self.base.default = Some(value.into());
                self
            }

            /// Changes refresh the form on the server.
            #[must_use]
            pub fn live(mut self) -> Self {
                self.base.live = true;
                self
            }

            #[must_use]
            pub fn live_on_blur(mut self) -> Self {
                self.base.live_on_blur = true;
                self
            }

            /// Leaves the value out of what is saved.
            #[must_use]
            pub fn dehydrated(mut self, dehydrated: bool) -> Self {
                self.base.dehydrated = dehydrated;
                self
            }

            #[must_use]
            pub fn autofocus(mut self) -> Self {
                self.base.autofocus = true;
                self
            }

            /// A validation rule beyond the field's own, e.g. `|| Rule::email()`.
            #[must_use]
            pub fn rule(mut self, rule: impl Fn() -> laravel::validation::Rule + Send + Sync + 'static) -> Self {
                self.base.extra_rules.push(std::sync::Arc::new(rule));
                self
            }
        }
    };
}
