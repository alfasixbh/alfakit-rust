//! `TagsInput` (a list of text) and `KeyValue` (a map of text), stored as JSON.

use laravel::validation::{Field as RuleField, InputValue, Rule, RuleError, ValidationRule};
use serde_json::{Map, Value, json};

use super::base::{FieldBase, truthy};
use super::rules::IsArray;
use super::select::to_list;
use crate::component::Field;
use crate::record::Record;
use crate::scope::Scope;
use crate::validation::FieldRules;
use crate::{field_common, field_component, field_methods};

/// The translation keys of this module's UI strings (PHP `lang/en/forms.php`).
mod text {
    pub const KEY: &str = "forms.key_value.key";
    pub const VALUE: &str = "forms.key_value.value";
    pub const ADD_ROW: &str = "forms.key_value.add";
    pub const LOCKED: &str = "forms.key_value.locked";
}

// ---------------------------------------------------------------- TagsInput

/// Tags typed one by one; the state is a list of strings (or text joined by `separator()`).
#[derive(Clone)]
pub struct TagsInput {
    pub(crate) base: FieldBase,
    suggestions: Vec<String>,
    split_keys: Vec<String>,
    color: Option<String>,
    reorderable: bool,
    tag_prefix: Option<String>,
    tag_suffix: Option<String>,
    separator: Option<String>,
    trim: bool,
    nested_rules: Vec<(String, Rule)>,
}

field_methods!(TagsInput);
field_component!(TagsInput);

impl TagsInput {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            base: FieldBase::new(name),
            suggestions: Vec::new(),
            split_keys: vec!["Enter".into(), ",".into()],
            color: None,
            reorderable: false,
            tag_prefix: None,
            tag_suffix: None,
            separator: None,
            trim: false,
            nested_rules: Vec::new(),
        }
    }

    /// Tags offered while typing.
    #[must_use]
    pub fn suggestions(mut self, suggestions: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.suggestions = suggestions.into_iter().map(Into::into).collect();
        self
    }

    /// Keys that end a tag (default `Enter` and `,`).
    #[must_use]
    pub fn split_keys(mut self, keys: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.split_keys = keys.into_iter().map(Into::into).collect();
        self
    }

    /// Sets `color` (color).
    #[must_use]
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// Sets `reorderable` (reorderable).
    #[must_use]
    pub fn reorderable(mut self) -> Self {
        self.reorderable = true;
        self
    }

    /// Sets `tag_prefix` (tag prefix).
    #[must_use]
    pub fn tag_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.tag_prefix = Some(prefix.into());
        self
    }

    /// Sets `tag_suffix` (tag suffix).
    #[must_use]
    pub fn tag_suffix(mut self, suffix: impl Into<String>) -> Self {
        self.tag_suffix = Some(suffix.into());
        self
    }

    /// Stores the tags as text joined by `separator` instead of a JSON list.
    #[must_use]
    pub fn separator(mut self, separator: impl Into<String>) -> Self {
        self.separator = Some(separator.into());
        self
    }

    /// Trims each tag.
    #[must_use]
    pub fn trim(mut self) -> Self {
        self.trim = true;
        self
    }

    /// A rule every tag must pass (`nestedRecursiveRules`): `("min:2", Rule::min_length(2))`.
    #[must_use]
    pub fn nested_rule(mut self, name: impl Into<String>, rule: Rule) -> Self {
        self.nested_rules.push((name.into(), rule));
        self
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let props = crate::props![
            ("suggestions", if self.suggestions.is_empty() { Value::Null } else { json!(self.suggestions) }),
            ("splitKeys", &self.split_keys),
            ("color", &self.color),
            ("reorderable", truthy(self.reorderable)),
            ("tagPrefix", &self.tag_prefix),
            ("tagSuffix", &self.tag_suffix),
        ];

        self.base.to_schema("TagsInput", scope, props)
    }

    fn tags(&self, value: &Value) -> Vec<String> {
        to_list(Some(value))
            .into_iter()
            .filter_map(|tag| match tag {
                Value::String(text) => Some(if self.trim { text.trim().to_owned() } else { text }),
                Value::Number(number) => Some(number.to_string()),
                _ => None,
            })
            .filter(|tag| !tag.trim().is_empty())
            .collect()
    }
}

impl Field for TagsInput {
    field_common!();

    fn default_state(&self, _scope: &Scope) -> Value {
        self.base.default_or(json!([]))
    }

    fn hydrate(&self, record: &Record) -> Value {
        let value = match (record.get(self.base.path()), &self.separator) {
            (Some(Value::String(text)), Some(separator)) if !text.trim_start().starts_with('[') => {
                if text.is_empty() {
                    json!([])
                } else {
                    json!(text.split(separator.as_str()).collect::<Vec<_>>())
                }
            }
            (value, _) => Value::Array(to_list(value)),
        };

        self.base.format(value)
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        let tags = self.tags(&value);

        self.base.finish(match &self.separator {
            Some(separator) => json!(tags.join(separator)),
            None => json!(tags),
        })
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        self.base.rules_with(scope, |rules| {
            rules.add("array", Rule::custom(IsArray));

            if !self.nested_rules.is_empty() {
                // Each tag's rules report Laravel's lines in the request's language (`tags.*`).
                let kind = crate::validation::messages::ValueKind::of(self.nested_rules.iter().map(|(name, _)| name.as_str()));
                let translated = self
                    .nested_rules
                    .iter()
                    .map(|(name, rule)| crate::validation::messages::translate(&scope.translator, rule.clone(), Some(name.split(':').next().unwrap_or_default()), kind))
                    .collect();
                rules.push(Rule::custom(EachTag(translated)));
            }
        })
    }
}

/// Runs rules on every tag (`tags.*`), reporting the first failure on the field.
struct EachTag(Vec<Rule>);

impl ValidationRule for EachTag {
    async fn validate(&self, field: &RuleField<'_>) -> Result<(), RuleError> {
        let Some(InputValue::Array(items)) = field.value else { return Ok(()) };
        let tags: Vec<Value> = items.iter().filter_map(|item| item.as_str().map(|text| json!(text))).collect();

        for tag in tags {
            let input = json!({ "tag": tag }).as_object().cloned().unwrap_or_default();
            let rules = laravel::validation::Rules::new().field("tag", self.0.clone()).label("tag", field.label());

            if let Err(laravel::validation::ValidationError::Invalid(invalid)) = rules.validate(&input).await
                && let Some(message) = invalid.errors().values().flatten().next()
            {
                return Err(RuleError::invalid(message.clone()));
            }
        }

        Ok(())
    }
}

// ---------------------------------------------------------------- KeyValue

/// Rows of keys and values; the state is a JSON object.
#[derive(Clone)]
pub struct KeyValue {
    pub(crate) base: FieldBase,
    key_label: Option<String>,
    value_label: Option<String>,
    key_placeholder: Option<String>,
    value_placeholder: Option<String>,
    add_action_label: Option<String>,
    addable: bool,
    deletable: bool,
    reorderable: bool,
    editable_keys: bool,
    editable_values: bool,
}

field_methods!(KeyValue);
field_component!(KeyValue);

/// A map, or the renderer's rows (`[{key, value}]`), as a map (blank keys dropped).
fn to_map(value: &Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map.iter().filter(|(key, _)| !key.trim().is_empty()).map(|(key, value)| (key.clone(), value.clone())).collect(),
        Value::Array(rows) => rows
            .iter()
            .filter_map(|row| {
                let key = match row.get("key")? {
                    Value::String(text) if !text.trim().is_empty() => text.clone(),
                    Value::Number(number) => number.to_string(),
                    _ => return None,
                };
                Some((key, row.get("value").cloned().unwrap_or(Value::Null)))
            })
            .collect(),
        Value::String(text) => serde_json::from_str::<Value>(text).ok().map(|value| to_map(&value)).unwrap_or_default(),
        _ => Map::new(),
    }
}

impl KeyValue {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            base: FieldBase::new(name),
            key_label: None,
            value_label: None,
            key_placeholder: None,
            value_placeholder: None,
            add_action_label: None,
            addable: true,
            deletable: true,
            reorderable: false,
            editable_keys: true,
            editable_values: true,
        }
    }

    /// Sets `key_label` (key label).
    #[must_use]
    pub fn key_label(mut self, label: impl Into<String>) -> Self {
        self.key_label = Some(label.into());
        self
    }

    /// Sets `value_label` (value label).
    #[must_use]
    pub fn value_label(mut self, label: impl Into<String>) -> Self {
        self.value_label = Some(label.into());
        self
    }

    /// Sets `key_placeholder` (key placeholder).
    #[must_use]
    pub fn key_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.key_placeholder = Some(placeholder.into());
        self
    }

    /// Sets `value_placeholder` (value placeholder).
    #[must_use]
    pub fn value_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.value_placeholder = Some(placeholder.into());
        self
    }

    /// Sets `add_action_label` (add action label).
    #[must_use]
    pub fn add_action_label(mut self, label: impl Into<String>) -> Self {
        self.add_action_label = Some(label.into());
        self
    }

    /// Rows can be added (default on; refused on save when off).
    #[must_use]
    pub fn addable(mut self, addable: bool) -> Self {
        self.addable = addable;
        self
    }

    /// Rows can be deleted (default on; refused on save when off).
    #[must_use]
    pub fn deletable(mut self, deletable: bool) -> Self {
        self.deletable = deletable;
        self
    }

    /// Sets `reorderable` (reorderable).
    #[must_use]
    pub fn reorderable(mut self) -> Self {
        self.reorderable = true;
        self
    }

    /// Keys can be edited (default on; refused on save when off).
    #[must_use]
    pub fn editable_keys(mut self, editable: bool) -> Self {
        self.editable_keys = editable;
        self
    }

    /// Values can be edited (default on; refused on save when off).
    #[must_use]
    pub fn editable_values(mut self, editable: bool) -> Self {
        self.editable_values = editable;
        self
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let props = crate::props![
            ("keyLabel", self.key_label.clone().unwrap_or_else(|| scope.t(text::KEY))),
            ("valueLabel", self.value_label.clone().unwrap_or_else(|| scope.t(text::VALUE))),
            ("keyPlaceholder", &self.key_placeholder),
            ("valuePlaceholder", &self.value_placeholder),
            ("addActionLabel", self.add_action_label.clone().unwrap_or_else(|| scope.t(text::ADD_ROW))),
            ("addable", self.addable),
            ("deletable", self.deletable),
            ("reorderable", self.reorderable),
            ("editableKeys", self.editable_keys),
            ("editableValues", self.editable_values),
        ];

        self.base.to_schema("KeyValue", scope, props)
    }

    fn locked(&self) -> bool {
        !self.addable || !self.deletable || !self.editable_keys || !self.editable_values
    }
}

fn map_or_empty_list(map: Map<String, Value>) -> Value {
    if map.is_empty() { json!([]) } else { Value::Object(map) }
}

impl Field for KeyValue {
    field_common!();

    fn default_state(&self, _scope: &Scope) -> Value {
        self.base.default_or(json!([]))
    }

    fn hydrate(&self, record: &Record) -> Value {
        self.base.format(map_or_empty_list(to_map(record.get(self.base.path()).unwrap_or(&Value::Null))))
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        self.base.finish(map_or_empty_list(to_map(&value)))
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        let server = scope.record.as_ref().map(|record| to_map(record.get(self.base.path()).unwrap_or(&Value::Null)));

        self.base.rules_with(scope, |rules| {
            rules.add("array", Rule::custom(IsArray));

            if self.locked()
                && let Some(server) = server
            {
                rules.push(Rule::custom(Locks {
                    server,
                    message: scope.t(text::LOCKED),
                    addable: self.addable,
                    deletable: self.deletable,
                    editable_keys: self.editable_keys,
                    editable_values: self.editable_values,
                }));
            }
        })
    }
}

/// Refuses rows added, deleted or edited when the field doesn't allow it (compared with the
/// record's rows).
struct Locks {
    server: Map<String, Value>,
    /// `forms.key_value.locked` in the request's language.
    message: String,
    addable: bool,
    deletable: bool,
    editable_keys: bool,
    editable_values: bool,
}

fn input_to_json(value: &InputValue) -> Value {
    match value {
        InputValue::Null => Value::Null,
        InputValue::Bool(flag) => json!(flag),
        InputValue::Number(number) => serde_json::from_str(number.as_str()).unwrap_or(Value::Null),
        InputValue::String(text) => json!(text),
        InputValue::Array(items) => Value::Array(items.iter().map(input_to_json).collect()),
        InputValue::Object(object) => Value::Object(object.iter().map(|(key, value)| (key.to_string(), input_to_json(value))).collect()),
        _ => Value::Null,
    }
}

impl ValidationRule for Locks {
    async fn validate(&self, field: &RuleField<'_>) -> Result<(), RuleError> {
        let client = to_map(&field.value.map(input_to_json).unwrap_or(Value::Null));
        let text = |value: &Value| match value {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        let mut ok = true;

        if !self.editable_keys {
            if !self.addable && client.keys().any(|key| !self.server.contains_key(key)) {
                ok = false;
            }
            if !self.deletable && self.server.keys().any(|key| !client.contains_key(key)) {
                ok = false;
            }
        } else if (!self.addable && client.len() > self.server.len()) || (!self.deletable && client.len() < self.server.len()) {
            ok = false;
        }

        if !self.editable_values && client.iter().any(|(key, value)| self.server.get(key).is_some_and(|server| text(server) != text(value))) {
            ok = false;
        }

        if ok { Ok(()) } else { Err(field.reject(self.message.as_str())) }
    }

    fn implicit(&self) -> bool {
        true
    }
}
