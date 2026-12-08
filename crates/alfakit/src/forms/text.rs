//! `TextInput` and `Textarea`.

use laravel::validation::Rule;
use serde_json::{Map, Value, json};

use super::affixes::Affixes;
use super::base::{FieldBase, number, truthy};
use super::rules::{Bound, Integer, Numeric, numeric_text};
use super::translatable::Translatable;
use crate::component::Field;
use crate::record::Record;
use crate::scope::Scope;
use crate::validation::FieldRules;
use crate::{affix_methods, field_common, field_component, field_methods};

/// The tel pattern PHP's `TextInput::tel()` validates against by default.
pub const DEFAULT_TEL_REGEX: &str = r"/^[+]*[(]{0,1}[0-9]{1,4}[)]{0,1}[-\s\.\/0-9]*$/";

/// Strips PHP's `/…/` delimiters (and flags) from a pattern.
pub(crate) fn php_pattern(pattern: &str) -> String {
    match pattern.strip_prefix('/').and_then(|rest| rest.rsplit_once('/')) {
        Some((body, flags)) if flags.chars().all(|c| c.is_ascii_alphabetic()) => {
            if flags.contains('i') { format!("(?i){body}") } else { body.to_owned() }
        }
        _ => pattern.to_owned(),
    }
}

// ---------------------------------------------------------------- TextInput

/// A one-line input: text, email, password, number, tel or URL.
#[derive(Clone)]
pub struct TextInput {
    pub(crate) base: FieldBase,
    pub(crate) affixes: Affixes,
    input_type: &'static str,
    email: bool,
    password: bool,
    numeric: bool,
    integer: bool,
    tel: bool,
    url: bool,
    revealable: bool,
    tel_regex: Option<String>,
    min_length: Option<usize>,
    max_length: Option<usize>,
    min_value: Option<f64>,
    max_value: Option<f64>,
    step: Option<Value>,
    mask: Option<String>,
    autocomplete: Option<String>,
    autocapitalize: Option<String>,
    copyable: bool,
    copy_message: Option<String>,
    copy_message_duration: Option<u64>,
    input_mode: Option<String>,
    datalist: Vec<String>,
    trim: bool,
    strip_characters: Vec<String>,
    translatable: Option<Translatable>,
}

field_methods!(TextInput);
field_component!(TextInput);
affix_methods!(TextInput);

impl TextInput {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            base: FieldBase::new(name),
            affixes: Affixes::default(),
            input_type: "text",
            email: false,
            password: false,
            numeric: false,
            integer: false,
            tel: false,
            url: false,
            revealable: false,
            tel_regex: None,
            min_length: None,
            max_length: None,
            min_value: None,
            max_value: None,
            step: None,
            mask: None,
            autocomplete: None,
            autocapitalize: None,
            copyable: false,
            copy_message: None,
            copy_message_duration: None,
            input_mode: None,
            datalist: Vec::new(),
            trim: false,
            strip_characters: Vec::new(),
            translatable: None,
        }
    }

    /// Sets `email` (email).
    #[must_use]
    pub fn email(mut self) -> Self {
        self.email = true;
        self
    }

    /// Sets `password` (password).
    #[must_use]
    pub fn password(mut self) -> Self {
        self.password = true;
        self
    }

    /// A show/hide button on a password input.
    #[must_use]
    pub fn revealable(mut self) -> Self {
        self.revealable = true;
        self
    }

    /// A number (saved as a number).
    #[must_use]
    pub fn numeric(mut self) -> Self {
        self.numeric = true;
        self
    }

    /// A whole number (saved as an integer).
    #[must_use]
    pub fn integer(mut self) -> Self {
        self.integer = true;
        self
    }

    /// Sets `tel` (tel).
    #[must_use]
    pub fn tel(mut self) -> Self {
        self.tel = true;
        self
    }

    /// The pattern a `tel()` input is validated against (`/^[0-9]+$/`).
    #[must_use]
    pub fn tel_regex(mut self, regex: impl Into<String>) -> Self {
        self.tel_regex = Some(regex.into());
        self
    }

    /// Sets `url` (url).
    #[must_use]
    pub fn url(mut self) -> Self {
        self.url = true;
        self
    }

    /// The HTML input type for anything else (`"color"`, `"search"`).
    #[must_use]
    pub fn input_type(mut self, input_type: &'static str) -> Self {
        self.input_type = input_type;
        self
    }

    /// Sets `min_length` (min length).
    #[must_use]
    pub fn min_length(mut self, length: usize) -> Self {
        self.min_length = Some(length);
        self
    }

    /// Sets `max_length` (max length).
    #[must_use]
    pub fn max_length(mut self, length: usize) -> Self {
        self.max_length = Some(length);
        self
    }

    /// Exactly `length` characters.
    #[must_use]
    pub fn length(self, length: usize) -> Self {
        self.min_length(length).max_length(length)
    }

    /// Sets `min_value` (min value).
    #[must_use]
    pub fn min_value(mut self, value: impl Into<f64>) -> Self {
        self.min_value = Some(value.into());
        self
    }

    /// Sets `max_value` (max value).
    #[must_use]
    pub fn max_value(mut self, value: impl Into<f64>) -> Self {
        self.max_value = Some(value.into());
        self
    }

    /// The number input's step (`0.01`, `"any"`).
    #[must_use]
    pub fn step(mut self, step: impl Into<Value>) -> Self {
        self.step = Some(match step.into() {
            Value::Number(n) => n.as_f64().map_or(Value::Number(n), number),
            other => other,
        });
        self
    }

    /// An input mask (`99-99`, `9,999.99`).
    #[must_use]
    pub fn mask(mut self, mask: impl Into<String>) -> Self {
        self.mask = Some(mask.into());
        self
    }

    /// `autocomplete="…"`; `autocomplete_off()` for `off`.
    #[must_use]
    pub fn autocomplete(mut self, value: impl Into<String>) -> Self {
        self.autocomplete = Some(value.into());
        self
    }

    /// Sets `autocomplete_off` (autocomplete off).
    #[must_use]
    pub fn autocomplete_off(self) -> Self {
        self.autocomplete("off")
    }

    /// Sets `autocapitalize` (autocapitalize).
    #[must_use]
    pub fn autocapitalize(mut self, value: impl Into<String>) -> Self {
        self.autocapitalize = Some(value.into());
        self
    }

    /// A copy button; `copy_message` / `copy_message_duration` customise its toast.
    #[must_use]
    pub fn copyable(mut self) -> Self {
        self.copyable = true;
        self
    }

    /// Sets `copy_message` (copy message).
    #[must_use]
    pub fn copy_message(mut self, message: impl Into<String>) -> Self {
        self.copy_message = Some(message.into());
        self
    }

    /// Sets `copy_message_duration` (copy message duration).
    #[must_use]
    pub fn copy_message_duration(mut self, milliseconds: u64) -> Self {
        self.copy_message_duration = Some(milliseconds);
        self
    }

    /// Sets `input_mode` (input mode).
    #[must_use]
    pub fn input_mode(mut self, mode: impl Into<String>) -> Self {
        self.input_mode = Some(mode.into());
        self
    }

    /// Suggestions shown while typing.
    #[must_use]
    pub fn datalist(mut self, options: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.datalist = options.into_iter().map(Into::into).collect();
        self
    }

    /// Trims whitespace before validating and saving.
    #[must_use]
    pub fn trim(mut self) -> Self {
        self.trim = true;
        self
    }

    /// Characters removed before validating and saving (a mask's separators).
    #[must_use]
    pub fn strip_characters(mut self, characters: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.strip_characters = characters.into_iter().map(Into::into).collect();
        self
    }

    /// One value per language (`["en", "ar"]`), stored as JSON.
    #[must_use]
    pub fn translatable(mut self, locales: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.translatable = Some(Translatable { locales: locales.into_iter().map(Into::into).collect(), required_locales: None });
        self
    }

    /// The languages that must be filled when the field is required.
    #[must_use]
    pub fn required_locales(mut self, locales: impl IntoIterator<Item = impl Into<String>>) -> Self {
        if let Some(translatable) = &mut self.translatable {
            translatable.required_locales = Some(locales.into_iter().map(Into::into).collect());
        }
        self
    }

    fn is_number(&self) -> bool {
        self.numeric || self.integer
    }

    /// The HTML input type, as PHP picks it.
    pub fn resolved_input_type(&self) -> &'static str {
        match () {
            _ if self.email => "email",
            _ if self.password => "password",
            _ if self.is_number() && self.mask.is_some() => "text",
            _ if self.is_number() => "number",
            _ if self.tel => "tel",
            _ if self.url => "url",
            _ => self.input_type,
        }
    }

    fn resolved_input_mode(&self) -> Option<String> {
        if self.input_mode.is_some() || self.mask.is_none() {
            return self.input_mode.clone();
        }

        if self.integer {
            Some("numeric".into())
        } else if self.numeric {
            Some("decimal".into())
        } else {
            None
        }
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let mut props = Map::new();

        props.insert("inputType".into(), json!(self.resolved_input_type()));
        props.insert("revealable".into(), truthy(self.revealable));
        props.insert("minLength".into(), json!(self.min_length));
        props.insert("maxLength".into(), json!(self.max_length));
        props.insert("min".into(), self.min_value.map_or(Value::Null, number));
        props.insert("max".into(), self.max_value.map_or(Value::Null, number));
        props.insert("step".into(), self.step.clone().unwrap_or(Value::Null));
        props.insert("mask".into(), json!(self.mask));
        props.insert("autocomplete".into(), json!(self.autocomplete));
        props.insert("copyable".into(), truthy(self.copyable));

        if self.copyable {
            props.insert("copyMessage".into(), json!(self.copy_message));
            props.insert("copyMessageDuration".into(), json!(self.copy_message_duration));
        }

        props.insert("inputMode".into(), json!(self.resolved_input_mode()));
        props.insert("datalist".into(), if self.datalist.is_empty() { Value::Null } else { json!(self.datalist) });
        props.insert("autocapitalize".into(), json!(self.autocapitalize));
        self.affixes.extend(&mut props);

        let mut schema = self.base.to_schema("TextInput", scope, props);

        if let Some(translatable) = &self.translatable {
            schema["translatable"] = translatable.schema(self.base.required.get(scope));
            if let Value::Object(object) = &mut schema {
                object.remove("required");
            }
        }

        schema
    }

    /// `stripCharacters()` and `trim()`.
    fn clean(&self, value: Value) -> Value {
        match value {
            Value::String(mut text) => {
                for characters in &self.strip_characters {
                    text = text.replace(characters.as_str(), "");
                }
                if self.trim {
                    text = text.trim().to_owned();
                }
                Value::String(text)
            }
            other => other,
        }
    }

    fn dehydrate_one(&self, value: Value) -> Value {
        let value = self.clean(value);

        match &value {
            Value::Null => Value::Null,
            Value::String(text) if text.is_empty() => Value::Null,
            Value::String(text) if self.integer => text.trim().parse::<i64>().map_or(value.clone(), |integer| json!(integer)),
            Value::String(text) if self.numeric => numeric_text(text).map_or(value.clone(), |parsed| {
                text.trim().parse::<i64>().map_or_else(|_| number(parsed), |integer| json!(integer))
            }),
            _ => value,
        }
    }
}

impl Field for TextInput {
    field_common!();

    fn default_state(&self, _scope: &Scope) -> Value {
        match &self.translatable {
            Some(translatable) => translatable.hydrate(self.base.default.as_ref()),
            None => self.base.default_or(Value::Null),
        }
    }

    fn hydrate(&self, record: &Record) -> Value {
        let value = record.get(self.base.path());

        self.base.format(match &self.translatable {
            Some(translatable) => translatable.hydrate(value),
            None => value.cloned().unwrap_or(Value::Null),
        })
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        let value = match &self.translatable {
            Some(translatable) => translatable.dehydrate(value, |value| self.dehydrate_one(value)),
            None => self.dehydrate_one(value),
        };

        self.base.finish(value)
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        let rules = self.base.rules_with(scope, |rules| {
            if self.email {
                rules.add("email", Rule::email());
            }

            if self.integer {
                rules.add("integer", Rule::custom(Integer));
            } else if self.numeric {
                rules.add("numeric", Rule::custom(Numeric));
            } else {
                rules.add("string", Rule::string());
            }

            if self.tel {
                let pattern = self.tel_regex.clone().unwrap_or_else(|| DEFAULT_TEL_REGEX.to_owned());

                if let Ok(rule) = Rule::regex(php_pattern(&pattern)) {
                    rules.add(format!("regex:{pattern}"), rule);
                }
            }

            if self.url {
                rules.add("url", Rule::url(["http", "https"]));
            }

            let is_number = self.resolved_input_type() == "number" || self.is_number();

            if !is_number {
                if let Some(length) = self.min_length {
                    rules.add(format!("min:{length}"), Rule::min_length(length));
                }

                if let Some(length) = self.max_length {
                    rules.add(format!("max:{length}"), Rule::max_length(length));
                }
            }

            if let Some(value) = self.min_value {
                rules.add(format!("min:{}", super::rules::format_number(value)), Rule::custom(Bound { value, min: true }));
            }

            if let Some(value) = self.max_value {
                rules.add(format!("max:{}", super::rules::format_number(value)), Rule::custom(Bound { value, min: false }));
            }
        });

        match &self.translatable {
            Some(translatable) => translatable.rules(rules),
            None => rules,
        }
    }
}

// ---------------------------------------------------------------- Textarea

/// A multi-line text input.
#[derive(Clone)]
pub struct Textarea {
    pub(crate) base: FieldBase,
    rows: Option<u32>,
    cols: Option<u32>,
    min_length: Option<usize>,
    max_length: Option<usize>,
    autosize: bool,
    trim: bool,
    translatable: Option<Translatable>,
}

field_methods!(Textarea);
field_component!(Textarea);

impl Textarea {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self { base: FieldBase::new(name), rows: None, cols: None, min_length: None, max_length: None, autosize: false, trim: false, translatable: None }
    }

    /// Sets `rows` (rows).
    #[must_use]
    pub fn rows(mut self, rows: u32) -> Self {
        self.rows = Some(rows);
        self
    }

    /// Sets `cols` (cols).
    #[must_use]
    pub fn cols(mut self, cols: u32) -> Self {
        self.cols = Some(cols);
        self
    }

    /// Sets `min_length` (min length).
    #[must_use]
    pub fn min_length(mut self, length: usize) -> Self {
        self.min_length = Some(length);
        self
    }

    /// Sets `max_length` (max length).
    #[must_use]
    pub fn max_length(mut self, length: usize) -> Self {
        self.max_length = Some(length);
        self
    }

    /// Exactly `length` characters.
    #[must_use]
    pub fn length(self, length: usize) -> Self {
        self.min_length(length).max_length(length)
    }

    /// Grows with its content.
    #[must_use]
    pub fn autosize(mut self) -> Self {
        self.autosize = true;
        self
    }

    /// Turns Grammarly off for this textarea.
    #[must_use]
    pub fn disable_grammarly(self) -> Self {
        self.extra_input_attributes(json!({ "data-gramm": "false", "data-gramm_editor": "false", "data-enable-grammarly": "false" }))
    }

    /// Trims whitespace before validating and saving.
    #[must_use]
    pub fn trim(mut self) -> Self {
        self.trim = true;
        self
    }

    /// One value per language (`["en", "ar"]`), stored as JSON.
    #[must_use]
    pub fn translatable(mut self, locales: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.translatable = Some(Translatable { locales: locales.into_iter().map(Into::into).collect(), required_locales: None });
        self
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let props = crate::props![
            ("rows", self.rows),
            ("cols", self.cols),
            ("minLength", self.min_length),
            ("maxLength", self.max_length),
            ("autosize", truthy(self.autosize)),
        ];
        let mut schema = self.base.to_schema("Textarea", scope, props);

        if let Some(translatable) = &self.translatable {
            schema["translatable"] = translatable.schema(self.base.required.get(scope));
            if let Value::Object(object) = &mut schema {
                object.remove("required");
            }
        }

        schema
    }

    fn dehydrate_one(&self, value: Value) -> Value {
        match value {
            Value::String(text) => {
                let text = if self.trim { text.trim().to_owned() } else { text };
                if text.is_empty() { Value::Null } else { Value::String(text) }
            }
            other => other,
        }
    }
}

impl Field for Textarea {
    field_common!();

    fn default_state(&self, _scope: &Scope) -> Value {
        match &self.translatable {
            Some(translatable) => translatable.hydrate(self.base.default.as_ref()),
            None => self.base.default_or(Value::Null),
        }
    }

    fn hydrate(&self, record: &Record) -> Value {
        let value = record.get(self.base.path());

        self.base.format(match &self.translatable {
            Some(translatable) => translatable.hydrate(value),
            None => value.cloned().unwrap_or(Value::Null),
        })
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        let value = match &self.translatable {
            Some(translatable) => translatable.dehydrate(value, |value| self.dehydrate_one(value)),
            None => self.dehydrate_one(value),
        };

        self.base.finish(value)
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        let rules = self.base.rules_with(scope, |rules| {
            rules.add("string", Rule::string());

            if let Some(length) = self.min_length {
                rules.add(format!("min:{length}"), Rule::min_length(length));
            }

            if let Some(length) = self.max_length {
                rules.add(format!("max:{length}"), Rule::max_length(length));
            }
        });

        match &self.translatable {
            Some(translatable) => translatable.rules(rules),
            None => rules,
        }
    }
}
