//! Laravel rules that `laravel::validation::Rule` does not have (`numeric`, `integer`,
//! `boolean`, `array`, `in` on lists, numeric `min`/`max`, dates), as custom rules with
//! Laravel's English messages.

use laravel::validation::{Field, InputValue, Message, Rule, RuleError, ValidationRule};

/// A number as text: `12`, `-3.5`, `1e3`.
pub(crate) fn numeric_text(text: &str) -> Option<f64> {
    let text = text.trim();

    if text.is_empty() {
        return None;
    }

    text.parse::<f64>().ok().filter(|number| number.is_finite())
}

fn number_of(value: &InputValue) -> Option<f64> {
    match value {
        InputValue::Number(number) => number.as_str().parse::<f64>().ok(),
        InputValue::String(text) => numeric_text(text),
        _ => None,
    }
}

/// Laravel's `numeric`.
pub struct Numeric;

impl ValidationRule for Numeric {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value {
            Some(value) if number_of(value).is_some() => Ok(()),
            _ => Err(field.reject("The :attribute field must be a number.")),
        }
    }
}

/// Laravel's `integer`.
pub struct Integer;

impl ValidationRule for Integer {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let ok = match field.value {
            Some(InputValue::Number(number)) => number.as_i64().is_some(),
            Some(InputValue::String(text)) => {
                let text = text.strip_prefix(['-', '+']).unwrap_or(text);
                !text.is_empty() && text.chars().all(|c| c.is_ascii_digit())
            }
            _ => false,
        };

        if ok { Ok(()) } else { Err(field.reject("The :attribute field must be an integer.")) }
    }
}

/// Laravel's `boolean`: `true`, `false`, `0`, `1`, `"0"`, `"1"`.
pub struct Boolean;

impl ValidationRule for Boolean {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let ok = match field.value {
            Some(InputValue::Bool(_)) => true,
            Some(InputValue::Number(number)) => matches!(number.as_i64(), Some(0 | 1)),
            Some(InputValue::String(text)) => matches!(text.as_str(), "0" | "1" | "true" | "false"),
            _ => false,
        };

        if ok { Ok(()) } else { Err(field.reject("The :attribute field must be true or false.")) }
    }
}

/// Laravel's `array` (a list or a map).
pub struct IsArray;

impl ValidationRule for IsArray {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value {
            Some(InputValue::Array(_) | InputValue::Object(_)) => Ok(()),
            _ => Err(field.reject("The :attribute field must be an array.")),
        }
    }
}

fn text_of(value: &InputValue) -> Option<String> {
    match value {
        InputValue::String(text) => Some(text.clone()),
        InputValue::Number(number) => Some(number.as_str().to_owned()),
        InputValue::Bool(flag) => Some(if *flag { "1".into() } else { "0".into() }),
        _ => None,
    }
}

/// Laravel's `in:` for a value or each value of a list.
pub struct In(pub Vec<String>);

impl ValidationRule for In {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let allowed = |value: &InputValue| text_of(value).is_some_and(|text| self.0.contains(&text));
        let ok = match field.value {
            Some(InputValue::Array(items)) => items.iter().all(allowed),
            Some(InputValue::Null) | None => true,
            Some(value) => allowed(value),
        };

        if ok { Ok(()) } else { Err(field.reject("The selected :attribute is invalid.")) }
    }
}

/// Laravel's numeric `min:` / `max:` (after `numeric` or `integer`).
pub struct Bound {
    pub value: f64,
    pub min: bool,
}

impl ValidationRule for Bound {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(number) = field.value.and_then(number_of) else { return Ok(()) };
        let shown = format_number(self.value);

        if self.min && number < self.value {
            return Err(field.reject(Message::new("The :attribute field must be at least :min.").with("min", shown)));
        }

        if !self.min && number > self.value {
            return Err(field.reject(Message::new("The :attribute field must not be greater than :max.").with("max", shown)));
        }

        Ok(())
    }
}

/// Laravel's array `min:` / `max:` (item counts) after `array`.
pub struct Count {
    pub count: usize,
    pub min: bool,
}

impl ValidationRule for Count {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let length = match field.value {
            Some(InputValue::Array(items)) => items.len(),
            Some(InputValue::Object(object)) => object.len(),
            _ => return Ok(()),
        };
        let count = self.count;

        if self.min && length < count {
            return Err(field.reject(Message::new("The :attribute field must have at least :min items.").with("min", count.to_string())));
        }

        if !self.min && length > count {
            return Err(field.reject(Message::new("The :attribute field must not have more than :max items.").with("max", count.to_string())));
        }

        Ok(())
    }
}

/// A date (`Y-m-d`), date and time (`Y-m-d H:i[:s]`, `T` allowed) or time (`H:i[:s]`).
pub struct Date;

impl ValidationRule for Date {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(InputValue::as_str) {
            Some(text) if crate::forms::dates::parse(text).is_some() => Ok(()),
            _ => Err(field.reject("The :attribute field must be a valid date.")),
        }
    }
}

/// Laravel's `after_or_equal:` / `before_or_equal:` against a fixed date.
pub struct DateBound {
    pub date: String,
    pub after: bool,
}

impl ValidationRule for DateBound {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let (Some(value), Some(bound)) = (field.value.and_then(InputValue::as_str).and_then(crate::forms::dates::parse), crate::forms::dates::parse(&self.date)) else {
            return Ok(());
        };
        let date = &self.date;

        if self.after && value < bound {
            return Err(field.reject(Message::new("The :attribute field must be a date after or equal to :date.").with("date", date.clone())));
        }

        if !self.after && value > bound {
            return Err(field.reject(Message::new("The :attribute field must be a date before or equal to :date.").with("date", date.clone())));
        }

        Ok(())
    }
}

/// A colour in CSS notation: `rgb(…)`, `rgba(…)` or `hsl(…)`.
pub struct CssColor(pub &'static str);

impl ValidationRule for CssColor {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let ok = field.value.and_then(InputValue::as_str).is_some_and(|text| {
            let text = text.trim();
            let Some(inner) = text.strip_prefix(self.0).and_then(|rest| rest.strip_prefix('(')).and_then(|rest| rest.strip_suffix(')')) else {
                return false;
            };

            inner.split([',', ' ', '/']).filter(|part| !part.is_empty()).all(|part| numeric_text(part.trim_end_matches(['%', 'g', 'd', 'e', 'r'])).is_some())
        });

        if ok { Ok(()) } else { Err(field.reject("The :attribute field format is invalid.")) }
    }
}

/// A rule that runs a closure on the submitted value as JSON-like text.
pub fn custom(rule: impl ValidationRule + 'static) -> Rule {
    Rule::custom(rule)
}

/// `1000.5` → `1000.5`, `0.0` → `0` (PHP's number to string).
pub fn format_number(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 1e15 { format!("{}", value as i64) } else { format!("{value}") }
}
