//! Single-value fields with their own format: `ColorPicker`, `OneTimeCodeInput`, `CodeEditor`
//! and `MoneyInput`.

use laravel::validation::Rule;
use serde_json::{Map, Value, json};

use super::affixes::Affixes;
use super::base::{FieldBase, number, truthy};
use super::rules::{Bound, Numeric, format_number, numeric_text};
use super::text::php_pattern;
use crate::component::Field;
use crate::record::Record;
use crate::scope::Scope;
use crate::validation::FieldRules;
use crate::{affix_methods, field_common, field_component, field_methods};

fn empty_to_null(value: Value) -> Value {
    match value {
        Value::String(text) if text.is_empty() => Value::Null,
        other => other,
    }
}

fn stored(record: &Record, path: &str) -> Value {
    record.get(path).cloned().unwrap_or(Value::Null)
}

// ---------------------------------------------------------------- ColorPicker

const CHANNEL: &str = r"(25[0-5]|2[0-4]\d|1?\d?\d)";
const PERCENT: &str = r"(100|[1-9]?\d)%";
const HUE: &str = r"(360|3[0-5]\d|[12]?\d?\d)";

/// A colour, as `hex` (default), `rgb`, `rgba` or `hsl` text.
#[derive(Clone)]
pub struct ColorPicker {
    pub(crate) base: FieldBase,
    format: String,
}

field_methods!(ColorPicker);
field_component!(ColorPicker);

impl ColorPicker {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self { base: FieldBase::new(name), format: "hex".into() }
    }

    /// `"hex"`, `"rgb"`, `"rgba"` or `"hsl"`.
    #[must_use]
    pub fn format(mut self, format: impl Into<String>) -> Self {
        self.format = format.into();
        self
    }

    /// Sets `hex` (hex).
    #[must_use]
    pub fn hex(self) -> Self {
        self.format("hex")
    }

    /// Sets `rgb` (rgb).
    #[must_use]
    pub fn rgb(self) -> Self {
        self.format("rgb")
    }

    /// Sets `rgba` (rgba).
    #[must_use]
    pub fn rgba(self) -> Self {
        self.format("rgba")
    }

    /// Sets `hsl` (hsl).
    #[must_use]
    pub fn hsl(self) -> Self {
        self.format("hsl")
    }

    /// The pattern of a non-hex format, in PHP notation.
    fn pattern(&self) -> Option<String> {
        match self.format.as_str() {
            "rgb" => Some(format!(r"/^rgb\(\s*{CHANNEL}\s*,\s*{CHANNEL}\s*,\s*{CHANNEL}\s*\)$/i")),
            "rgba" => Some(format!(r"/^rgba\(\s*{CHANNEL}\s*,\s*{CHANNEL}\s*,\s*{CHANNEL}\s*,\s*(0|1|0?\.\d+|1\.0+)\s*\)$/i")),
            "hsl" => Some(format!(r"/^hsl\(\s*{HUE}\s*,\s*{PERCENT}\s*,\s*{PERCENT}\s*\)$/i")),
            _ => None,
        }
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        self.base.to_schema("ColorPicker", scope, crate::props![("format", &self.format)])
    }
}

impl Field for ColorPicker {
    field_common!();

    fn default_state(&self, _scope: &Scope) -> Value {
        self.base.default_or(Value::Null)
    }

    fn hydrate(&self, record: &Record) -> Value {
        self.base.format(stored(record, self.base.path()))
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        self.base.finish(empty_to_null(value))
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        self.base.rules_with(scope, |rules| match self.pattern() {
            Some(pattern) => {
                if let Ok(rule) = Rule::regex(php_pattern(&pattern)) {
                    rules.add(format!("regex:{pattern}"), rule);
                }
            }
            None => {
                rules.add("hex_color", Rule::hex_color());
            }
        })
    }
}

// ---------------------------------------------------------------- OneTimeCodeInput

/// A code of digits typed in separate boxes (two-factor codes).
#[derive(Clone)]
pub struct OneTimeCodeInput {
    pub(crate) base: FieldBase,
    length: usize,
    submit_on_completion: bool,
}

field_methods!(OneTimeCodeInput);
field_component!(OneTimeCodeInput);

impl OneTimeCodeInput {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self { base: FieldBase::new(name), length: 6, submit_on_completion: false }
    }

    /// The number of digits (default 6).
    #[must_use]
    pub fn length(mut self, length: usize) -> Self {
        self.length = length;
        self
    }

    /// Submits the form when the last digit is typed.
    #[must_use]
    pub fn submit_on_completion(mut self) -> Self {
        self.submit_on_completion = true;
        self
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        self.base.to_schema("OneTimeCodeInput", scope, crate::props![("length", self.length), ("submitOnCompletion", truthy(self.submit_on_completion))])
    }
}

impl Field for OneTimeCodeInput {
    field_common!();

    fn default_state(&self, _scope: &Scope) -> Value {
        self.base.default_or(Value::Null)
    }

    fn hydrate(&self, record: &Record) -> Value {
        self.base.format(stored(record, self.base.path()))
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        let code = match value {
            Value::String(text) => text.split_whitespace().collect::<String>(),
            Value::Number(number) => number.to_string(),
            _ => String::new(),
        };

        self.base.finish(if code.is_empty() { Value::Null } else { json!(code) })
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        self.base.rules_with(scope, |rules| {
            rules.add(format!("digits:{}", self.length), Rule::digits(self.length));
        })
    }
}

// ---------------------------------------------------------------- CodeEditor

/// Source code with highlighting.
#[derive(Clone)]
pub struct CodeEditor {
    pub(crate) base: FieldBase,
    language: Option<String>,
    line_numbers: bool,
    wrap: bool,
    tab_size: u32,
    min_height: Option<u32>,
    max_height: Option<u32>,
    max_length: Option<usize>,
}

field_methods!(CodeEditor);
field_component!(CodeEditor);

impl CodeEditor {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self { base: FieldBase::new(name), language: None, line_numbers: true, wrap: false, tab_size: 4, min_height: None, max_height: None, max_length: None }
    }

    /// `"php"`, `"javascript"`, `"json"`, `"html"`, `"css"`, `"sql"`, `"markdown"`, …
    #[must_use]
    pub fn language(mut self, language: impl Into<String>) -> Self {
        self.language = Some(language.into());
        self
    }

    /// Sets `line_numbers` (line numbers).
    #[must_use]
    pub fn line_numbers(mut self, shown: bool) -> Self {
        self.line_numbers = shown;
        self
    }

    /// Wraps long lines.
    #[must_use]
    pub fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }

    /// Sets `tab_size` (tab size).
    #[must_use]
    pub fn tab_size(mut self, size: u32) -> Self {
        self.tab_size = size;
        self
    }

    /// In pixels.
    #[must_use]
    pub fn min_height(mut self, height: u32) -> Self {
        self.min_height = Some(height);
        self
    }

    /// In pixels.
    #[must_use]
    pub fn max_height(mut self, height: u32) -> Self {
        self.max_height = Some(height);
        self
    }

    /// Sets `max_length` (max length).
    #[must_use]
    pub fn max_length(mut self, length: usize) -> Self {
        self.max_length = Some(length);
        self
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let props = crate::props![
            ("language", &self.language),
            ("lineNumbers", self.line_numbers),
            ("wrap", truthy(self.wrap)),
            ("tabSize", self.tab_size),
            ("minHeight", self.min_height),
            ("maxHeight", self.max_height),
            ("maxLength", self.max_length),
        ];

        self.base.to_schema("CodeEditor", scope, props)
    }
}

impl Field for CodeEditor {
    field_common!();

    fn default_state(&self, _scope: &Scope) -> Value {
        self.base.default_or(Value::Null)
    }

    fn hydrate(&self, record: &Record) -> Value {
        self.base.format(stored(record, self.base.path()))
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        self.base.finish(empty_to_null(value))
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        self.base.rules_with(scope, |rules| {
            rules.add("string", Rule::string());

            if let Some(length) = self.max_length {
                rules.add(format!("max:{length}"), Rule::max_length(length));
            }
        })
    }
}

// ---------------------------------------------------------------- MoneyInput

/// The decimals of a currency (ISO 4217 minor units; 2 when not listed).
pub fn currency_decimals(code: &str) -> u32 {
    match code.to_uppercase().as_str() {
        "BHD" | "IQD" | "JOD" | "KWD" | "LYD" | "OMR" | "TND" => 3,
        "BIF" | "CLP" | "DJF" | "GNF" | "ISK" | "JPY" | "KMF" | "KRW" | "PYG" | "RWF" | "UGX" | "UYI" | "VND" | "VUV" | "XAF" | "XOF" | "XPF" => 0,
        "CLF" | "UYW" => 4,
        _ => 2,
    }
}

/// An amount of money in a currency, shown with the currency's decimals; stored as a decimal
/// string (`"12.50"`) or, with `minor_units()`, as an integer of minor units (`1250`).
#[derive(Clone)]
pub struct MoneyInput {
    pub(crate) base: FieldBase,
    pub(crate) affixes: Affixes,
    /// The input's own currency; the panel's (the scope's) when `None`.
    currency: Option<String>,
    minor_units: bool,
    min_value: Option<f64>,
    max_value: Option<f64>,
}

field_methods!(MoneyInput);
field_component!(MoneyInput);
affix_methods!(MoneyInput);

impl MoneyInput {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self { base: FieldBase::new(name), affixes: Affixes::default(), currency: None, minor_units: false, min_value: None, max_value: None }
    }

    /// The ISO currency code (default the panel's, `Panel::currency`, as PHP's
    /// `getCurrency()` falls back to `alfakit()->getCurrency()`).
    #[must_use]
    pub fn currency(mut self, code: impl Into<String>) -> Self {
        let code = code.into().trim().to_uppercase();
        self.currency = (!code.is_empty()).then_some(code);
        self
    }

    /// The input's currency, else the scope's (the panel's).
    fn currency_in(&self, scope: &Scope) -> String {
        self.currency.clone().unwrap_or_else(|| scope.formatting.currency.to_uppercase())
    }

    /// Stores integer minor units (cents) instead of a decimal string.
    #[must_use]
    pub fn minor_units(mut self) -> Self {
        self.minor_units = true;
        self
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

    fn decimals(&self, scope: &Scope) -> u32 {
        currency_decimals(&self.currency_in(scope))
    }

    fn fixed(&self, amount: f64, scope: &Scope) -> String {
        format!("{amount:.*}", self.decimals(scope) as usize)
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let mut props = Map::new();
        props.insert("currency".into(), json!(self.currency_in(scope)));
        props.insert("decimals".into(), json!(self.decimals(scope)));
        props.insert("min".into(), self.min_value.map_or(Value::Null, number));
        props.insert("max".into(), self.max_value.map_or(Value::Null, number));
        self.affixes.extend(&mut props);

        self.base.to_schema("MoneyInput", scope, props)
    }

    fn amount_of(value: &Value) -> Option<f64> {
        match value {
            Value::Number(number) => number.as_f64(),
            Value::String(text) => numeric_text(text),
            _ => None,
        }
    }
}

impl Field for MoneyInput {
    field_common!();

    fn default_state(&self, _scope: &Scope) -> Value {
        self.base.default_or(Value::Null)
    }

    /// Without a scope: the default currency (USD) unless the input sets one.
    fn hydrate(&self, record: &Record) -> Value {
        self.hydrate_in(record, &Scope::new("", Default::default()))
    }

    fn hydrate_in(&self, record: &Record, scope: &Scope) -> Value {
        let value = stored(record, self.base.path());
        let value = match Self::amount_of(&value) {
            Some(amount) if self.minor_units => json!(self.fixed(amount / 10f64.powi(self.decimals(scope) as i32), scope)),
            Some(amount) => json!(self.fixed(amount, scope)),
            None => value,
        };

        self.base.format(value)
    }

    fn dehydrate(&self, value: Value, scope: &Scope) -> Option<Value> {
        let value = match Self::amount_of(&value) {
            Some(amount) if self.minor_units => json!((amount * 10f64.powi(self.decimals(scope) as i32)).round() as i64),
            Some(amount) => json!(self.fixed(amount, scope)),
            None => empty_to_null(value),
        };

        self.base.finish(value)
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        self.base.rules_with(scope, |rules| {
            let decimals = self.decimals(scope) as usize;

            rules.add("numeric", Rule::custom(Numeric));
            rules.add(format!("decimal:0,{decimals}"), Rule::decimal_between(0, decimals));

            if let Some(value) = self.min_value {
                rules.add(format!("min:{}", format_number(value)), Rule::custom(Bound { value, min: true }));
            }

            if let Some(value) = self.max_value {
                rules.add(format!("max:{}", format_number(value)), Rule::custom(Bound { value, min: false }));
            }
        })
    }
}
