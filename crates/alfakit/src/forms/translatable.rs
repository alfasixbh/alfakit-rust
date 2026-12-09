//! `translatable()`: a text field edited once per language, its state a map of locale code to
//! text (`{"en": "Hello", "fr": "Bonjour"}`), stored as JSON (the PHP package's
//! `CanBeTranslatable`).

use serde_json::{Map, Value, json};

use crate::validation::FieldRules;

/// Known locales: code, native name, right to left.
const LOCALES: &[(&str, &str, bool)] = &[
    ("ar", "العربية", true),
    ("de", "Deutsch", false),
    ("en", "English", false),
    ("es", "Español", false),
    ("fa", "فارسی", true),
    ("fr", "Français", false),
    ("he", "עברית", true),
    ("hi", "हिन्दी", false),
    ("id", "Bahasa Indonesia", false),
    ("it", "Italiano", false),
    ("ja", "日本語", false),
    ("ko", "한국어", false),
    ("nl", "Nederlands", false),
    ("pl", "Polski", false),
    ("pt", "Português", false),
    ("ru", "Русский", false),
    ("sv", "Svenska", false),
    ("tr", "Türkçe", false),
    ("uk", "Українська", false),
    ("ur", "اردو", true),
    ("zh", "中文", false),
];

/// The languages a translatable field edits.
#[derive(Clone, Default)]
pub struct Translatable {
    pub locales: Vec<String>,
    pub required_locales: Option<Vec<String>>,
}

impl Translatable {
    /// The `translatable` key: each locale's code, tag, label, direction and whether it is
    /// required. `required` is whether the field itself is required.
    pub fn schema(&self, required: bool) -> Value {
        let required_locales = self.required_locales(required);
        let locales: Vec<Value> = self
            .locales
            .iter()
            .map(|code| {
                let (label, rtl) = LOCALES.iter().find(|(known, _, _)| known == code).map_or((code.as_str(), false), |(_, label, rtl)| (*label, *rtl));

                json!({
                    "code": code,
                    "tag": code.replace('_', "-"),
                    "label": label,
                    "direction": if rtl { "rtl" } else { "ltr" },
                    "required": if required_locales.contains(code) { json!(true) } else { Value::Null },
                })
            })
            .collect();

        json!({ "locales": locales, "defaultLocale": self.locales.first().cloned().unwrap_or_else(|| "en".into()) })
    }

    /// The locales that must be filled when the field is required: `requiredLocales()` or the
    /// first (default) locale.
    pub fn required_locales(&self, required: bool) -> Vec<String> {
        if !required {
            return Vec::new();
        }

        match &self.required_locales {
            Some(locales) => locales.iter().filter(|code| self.locales.contains(code)).cloned().collect(),
            None => self.locales.first().cloned().into_iter().collect(),
        }
    }

    /// The field's rules as `array` with one entry per locale holding the field's own rules.
    pub fn rules(&self, field: FieldRules) -> FieldRules {
        let required = self.required_locales(field.required);
        let mut rules = FieldRules { label: field.label.clone(), nullable: true, ..FieldRules::default() };

        rules.add("array", laravel::validation::Rule::custom(super::rules::IsArray));

        for code in &self.locales {
            let mut locale = FieldRules { label: field.label.clone(), nullable: true, required: required.contains(code), ..FieldRules::default() };
            // Each locale gets the field's type rules (rules are rebuilt per locale).
            locale.names = field.names.clone();
            locale.rules = field.rules.clone();
            rules.nest(code.clone(), locale);
        }

        rules
    }

    /// A stored value (JSON text or a map) as a locale map.
    pub fn hydrate(&self, value: Option<&Value>) -> Value {
        let map = match value {
            Some(Value::Object(map)) => map.clone(),
            Some(Value::String(text)) => match serde_json::from_str::<Value>(text) {
                Ok(Value::Object(map)) => map,
                _ => self.locales.first().map(|code| Map::from_iter([(code.clone(), json!(text))])).unwrap_or_default(),
            },
            _ => Map::new(),
        };

        Value::Object(self.locales.iter().map(|code| (code.clone(), map.get(code).cloned().unwrap_or(Value::Null))).collect())
    }

    /// The locale map without empty languages, or `null` when all are empty.
    pub fn dehydrate(&self, value: Value, clean: impl Fn(Value) -> Value) -> Value {
        let Value::Object(map) = value else { return Value::Null };
        let kept: Map<String, Value> = self
            .locales
            .iter()
            .filter_map(|code| {
                let value = clean(map.get(code).cloned().unwrap_or(Value::Null));
                (!value.is_null() && value != json!("")).then(|| (code.clone(), value))
            })
            .collect();

        if kept.is_empty() { Value::Null } else { Value::Object(kept) }
    }
}
