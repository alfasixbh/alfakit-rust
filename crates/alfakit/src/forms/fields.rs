//! The first field types. The rest of the PHP package's fields follow the same pattern: embed
//! a `FieldBase`, add the type's own options, implement `Component` and `Field`.

use laravel::validation::Rule;
use serde_json::{Value, json};

use super::base::FieldBase;
use crate::component::{Component, Field, put};
use crate::field_methods;
use crate::record::Record;
use crate::scope::Scope;
use crate::validation::FieldRules;

macro_rules! field_component {
    ($type:ty) => {
        impl Component for $type {
            fn schema(&self, scope: &Scope) -> Value {
                self.to_schema(scope)
            }

            fn as_field(&self) -> Option<&dyn Field> {
                Some(self)
            }

            fn is_visible(&self, scope: &Scope) -> bool {
                !self.base.hidden.get(scope)
            }
        }
    };
}

// ---------------------------------------------------------------- TextInput

#[derive(Clone)]
pub struct TextInput {
    pub(crate) base: FieldBase,
    input_type: &'static str,
    max_length: Option<usize>,
    min_length: Option<usize>,
}

field_methods!(TextInput);
field_component!(TextInput);

impl TextInput {
    pub fn make(name: impl Into<String>) -> Self {
        Self { base: FieldBase::new(name), input_type: "text", max_length: None, min_length: None }
    }

    #[must_use]
    pub fn email(mut self) -> Self {
        self.input_type = "email";
        self
    }

    #[must_use]
    pub fn password(mut self) -> Self {
        self.input_type = "password";
        self
    }

    #[must_use]
    pub fn numeric(mut self) -> Self {
        self.input_type = "number";
        self
    }

    #[must_use]
    pub fn url(mut self) -> Self {
        self.input_type = "url";
        self
    }

    #[must_use]
    pub fn max_length(mut self, length: usize) -> Self {
        self.max_length = Some(length);
        self
    }

    #[must_use]
    pub fn min_length(mut self, length: usize) -> Self {
        self.min_length = Some(length);
        self
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let mut object = self.base.schema("TextInput", scope);

        object.insert("inputType".into(), json!(self.input_type));
        put(&mut object, "maxLength", self.max_length);
        put(&mut object, "minLength", self.min_length);

        Value::Object(object)
    }
}

impl Field for TextInput {
    fn state_path(&self) -> &str {
        &self.base.name
    }

    fn default_state(&self, _scope: &Scope) -> Value {
        self.base.default.clone().unwrap_or(Value::Null)
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        self.base.dehydrated.then_some(value)
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        let mut rules = self.base.rules(scope);

        match self.input_type {
            "email" => {
                rules.push(Rule::email());
            }
            "number" => {
                // Laravel Rust has no `numeric` rule: a number, optionally signed, with decimals.
                if let Ok(rule) = Rule::regex(r"^-?\d+(\.\d+)?$") {
                    rules.push(rule);
                }
            }
            "url" => {
                rules.push(Rule::url(["http", "https"]));
            }
            _ => {
                rules.push(Rule::string());
            }
        }

        if let Some(length) = self.max_length {
            rules.push(Rule::max_length(length));
        }

        if let Some(length) = self.min_length {
            rules.push(Rule::min_length(length));
        }

        rules
    }

    fn is_live(&self) -> bool {
        self.base.live || self.base.live_on_blur
    }
}

// ---------------------------------------------------------------- Textarea

#[derive(Clone)]
pub struct Textarea {
    pub(crate) base: FieldBase,
    rows: Option<u32>,
    max_length: Option<usize>,
}

field_methods!(Textarea);
field_component!(Textarea);

impl Textarea {
    pub fn make(name: impl Into<String>) -> Self {
        Self { base: FieldBase::new(name), rows: None, max_length: None }
    }

    #[must_use]
    pub fn rows(mut self, rows: u32) -> Self {
        self.rows = Some(rows);
        self
    }

    #[must_use]
    pub fn max_length(mut self, length: usize) -> Self {
        self.max_length = Some(length);
        self
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let mut object = self.base.schema("Textarea", scope);

        put(&mut object, "rows", self.rows);
        put(&mut object, "maxLength", self.max_length);

        Value::Object(object)
    }
}

impl Field for Textarea {
    fn state_path(&self) -> &str {
        &self.base.name
    }

    fn default_state(&self, _scope: &Scope) -> Value {
        self.base.default.clone().unwrap_or(Value::Null)
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        self.base.dehydrated.then_some(value)
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        let mut rules = self.base.rules(scope);

        rules.push(Rule::string());

        if let Some(length) = self.max_length {
            rules.push(Rule::max_length(length));
        }

        rules
    }

    fn is_live(&self) -> bool {
        self.base.live || self.base.live_on_blur
    }
}

// ---------------------------------------------------------------- Select

#[derive(Clone)]
pub struct Select {
    pub(crate) base: FieldBase,
    options: Vec<(Value, String)>,
    relationship: Option<String>,
    searchable: bool,
    multiple: bool,
}

field_methods!(Select);
field_component!(Select);

impl Select {
    pub fn make(name: impl Into<String>) -> Self {
        Self { base: FieldBase::new(name), options: Vec::new(), relationship: None, searchable: false, multiple: false }
    }

    /// `[("draft", "Draft"), …]`
    #[must_use]
    pub fn options<V: Into<Value>, L: Into<String>>(mut self, options: impl IntoIterator<Item = (V, L)>) -> Self {
        self.options = options.into_iter().map(|(value, label)| (value.into(), label.into())).collect();
        self
    }

    /// Options from a `belongs to` relationship of the resource's data source; the page loads
    /// them before building the schema (see `Select::with_options`).
    #[must_use]
    pub fn relationship(mut self, name: impl Into<String>) -> Self {
        self.relationship = Some(name.into());
        self
    }

    pub fn relationship_name(&self) -> Option<&str> {
        self.relationship.as_deref()
    }

    #[must_use]
    pub fn searchable(mut self) -> Self {
        self.searchable = true;
        self
    }

    #[must_use]
    pub fn multiple(mut self) -> Self {
        self.multiple = true;
        self
    }

    /// Sets the options loaded for a relationship.
    #[must_use]
    pub fn with_options(mut self, options: Vec<(Value, String)>) -> Self {
        self.options = options;
        self
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let mut object = self.base.schema("Select", scope);

        object.insert(
            "options".into(),
            Value::Array(self.options.iter().map(|(value, label)| json!({ "value": value, "label": label })).collect()),
        );
        put(&mut object, "searchable", self.searchable);
        put(&mut object, "multiple", self.multiple);

        if !self.multiple {
            object.insert("selectablePlaceholder".into(), json!(true));
        }

        Value::Object(object)
    }
}

impl Field for Select {
    fn state_path(&self) -> &str {
        &self.base.name
    }

    fn default_state(&self, _scope: &Scope) -> Value {
        self.base.default.clone().unwrap_or(if self.multiple { json!([]) } else { Value::Null })
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        self.base.dehydrated.then_some(value)
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        let mut rules = self.base.rules(scope);
        let allowed: Vec<String> = self
            .options
            .iter()
            .map(|(value, _)| match value {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            })
            .collect();

        if !allowed.is_empty() && !self.multiple {
            rules.push(Rule::one_of(allowed));
        }

        rules
    }

    fn is_live(&self) -> bool {
        self.base.live || self.base.live_on_blur
    }
}

// ---------------------------------------------------------------- Toggle

#[derive(Clone)]
pub struct Toggle {
    pub(crate) base: FieldBase,
    inline: bool,
}

field_methods!(Toggle);
field_component!(Toggle);

impl Toggle {
    pub fn make(name: impl Into<String>) -> Self {
        Self { base: FieldBase::new(name), inline: true }
    }

    #[must_use]
    pub fn inline(mut self, inline: bool) -> Self {
        self.inline = inline;
        self
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let mut object = self.base.schema("Toggle", scope);

        put(&mut object, "inline", self.inline);

        Value::Object(object)
    }
}

impl Field for Toggle {
    fn state_path(&self) -> &str {
        &self.base.name
    }

    fn default_state(&self, _scope: &Scope) -> Value {
        self.base.default.clone().unwrap_or(json!(false))
    }

    fn hydrate(&self, record: &Record) -> Value {
        match record.get(&self.base.name) {
            Some(Value::Bool(flag)) => json!(flag),
            Some(Value::Number(number)) => json!(number.as_i64().unwrap_or_default() != 0),
            Some(Value::String(text)) => json!(text == "1" || text == "true"),
            _ => json!(false),
        }
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        self.base.dehydrated.then(|| json!(matches!(value, Value::Bool(true))))
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        // The value is dehydrated to a boolean whatever was sent.
        self.base.rules(scope)
    }

    fn is_live(&self) -> bool {
        self.base.live
    }
}
