//! Options of the choice fields (`Select`, `Radio`, `CheckboxList`, `ToggleButtons`): values
//! with labels, optionally in groups, with descriptions, icons, colours and disabled values
//! (the PHP package's `HasOptions`). Values are sent as strings, as PHP sends them.

use std::sync::Arc;

use serde_json::{Map, Value, json};

/// A value as option text: `"draft"`, `1` → `"1"`, `true` → `"1"`.
pub fn value_key(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Bool(flag) => if *flag { "1" } else { "0" }.to_owned(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// Marks a label that is a translation key ([`phrase`]): the field translates it for the
/// request when it builds its schema ([`Options::localized`]), as PHP calls `__()` there.
const PHRASE_MARK: char = '\u{1}';

/// A label that is AlfaKit's translation key (`forms.select.boolean.true`), translated into
/// the request's language when the schema is built.
pub(crate) fn phrase(key: &str) -> String {
    format!("{PHRASE_MARK}{key}")
}

/// A label in a language: a [`phrase`] is translated, any other label is shown as given.
pub(crate) fn localize(label: &str, translator: &crate::i18n::Translator) -> String {
    label.strip_prefix(PHRASE_MARK).map_or_else(|| label.to_owned(), |key| translator.t(key, &[]))
}

/// One option or a labelled group of options.
#[derive(Clone)]
pub enum OptionEntry {
    Item(String, String),
    Group(String, Vec<(String, String)>),
}

/// The options of a field and their details.
#[derive(Clone, Default)]
pub struct Options {
    pub entries: Vec<OptionEntry>,
    pub descriptions: Map<String, Value>,
    pub icons: Map<String, Value>,
    pub colors: Map<String, Value>,
    pub disabled: Vec<String>,
    pub disable_when: Option<Arc<dyn Fn(&str) -> bool + Send + Sync>>,
}

impl Options {
    /// `[("draft", "Draft"), …]`.
    pub fn set<V: Into<Value>, L: Into<String>>(&mut self, options: impl IntoIterator<Item = (V, L)>) {
        self.entries = options.into_iter().map(|(value, label)| OptionEntry::Item(value_key(&value.into()), label.into())).collect();
    }

    /// Every option, groups flattened: `(value, label)` (AlfaKit's own labels in English; see
    /// [`Options::localized`]).
    pub fn flat(&self) -> Vec<(String, String)> {
        let english = crate::i18n::Translator::default();

        self.entries
            .iter()
            .flat_map(|entry| match entry {
                OptionEntry::Item(value, label) => vec![(value.clone(), localize(label, &english))],
                OptionEntry::Group(_, items) => items.iter().map(|(value, label)| (value.clone(), localize(label, &english))).collect(),
            })
            .collect()
    }

    /// `is empty`.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// `is disabled`.
    pub fn is_disabled(&self, value: &str) -> bool {
        self.disabled.iter().any(|disabled| disabled == value) || self.disable_when.as_ref().is_some_and(|when| when(value))
    }

    /// The values a user may pick (disabled ones are refused).
    pub fn enabled_values(&self) -> Vec<String> {
        self.flat().into_iter().map(|(value, _)| value).filter(|value| !self.is_disabled(value)).collect()
    }

    /// The label of a value.
    pub fn label_of(&self, value: &str) -> Option<String> {
        self.flat().into_iter().find(|(option, _)| option == value).map(|(_, label)| label)
    }

    fn item(&self, value: &str, label: &str, details: Details) -> Value {
        let mut option = Map::new();

        option.insert("value".into(), json!(value));
        option.insert("label".into(), json!(label));

        if details.descriptions
            && let Some(description) = self.descriptions.get(value).filter(|v| !v.is_null())
        {
            option.insert("description".into(), description.clone());
        }

        if details.icons
            && let Some(icon) = self.icons.get(value).and_then(Value::as_str)
        {
            option.insert("icon".into(), json!(crate::icons::resolve(icon)));
        }

        if details.colors
            && let Some(color) = self.colors.get(value).filter(|v| !v.is_null())
        {
            option.insert("color".into(), color.clone());
        }

        if self.is_disabled(value) {
            option.insert("disabled".into(), json!(true));
        }

        Value::Object(option)
    }

    /// The `options` key: `[{value, label, description?, icon?, color?, disabled?}]`, groups as
    /// `{label, options}`.
    /// The options with AlfaKit's own labels (Yes / No) in the request's language.
    pub(crate) fn localized(&self, scope: &crate::scope::Scope) -> Options {
        let translate = |label: &String| localize(label, &scope.translator);
        let entries = self
            .entries
            .iter()
            .map(|entry| match entry {
                OptionEntry::Item(value, label) => OptionEntry::Item(value.clone(), translate(label)),
                OptionEntry::Group(group, items) => OptionEntry::Group(group.clone(), items.iter().map(|(value, label)| (value.clone(), translate(label))).collect()),
            })
            .collect();

        Options { entries, ..self.clone() }
    }

    pub fn schema(&self, details: Details) -> Value {
        Value::Array(
            self.entries
                .iter()
                .map(|entry| match entry {
                    OptionEntry::Item(value, label) => self.item(value, label, details),
                    OptionEntry::Group(label, items) => {
                        json!({ "label": label, "options": items.iter().map(|(value, label)| self.item(value, label, details)).collect::<Vec<_>>() })
                    }
                })
                .collect(),
        )
    }

    /// Laravel's `in:"a","b"` for the enabled values.
    pub fn in_rule_name(&self) -> String {
        format!("in:{}", self.enabled_values().iter().map(|value| format!("\"{}\"", value.replace('"', "\"\""))).collect::<Vec<_>>().join(","))
    }
}

/// Which option details a field shows.
#[derive(Clone, Copy)]
pub struct Details {
    pub descriptions: bool,
    pub icons: bool,
    pub colors: bool,
}

impl Details {
    pub const ALL: Self = Self { descriptions: true, icons: true, colors: true };
}

/// The option builder methods, on a struct with an `options: Options`.
#[macro_export]
macro_rules! option_methods {
    ($type:ty) => {
        impl $type {
            /// `[("draft", "Draft"), …]`.
            #[must_use]
            pub fn options<V: Into<serde_json::Value>, L: Into<String>>(mut self, options: impl IntoIterator<Item = (V, L)>) -> Self {
                self.options.set(options);
                self
            }

            /// Options in labelled groups: `[("Open", vec![("draft", "Draft")]), …]`.
            #[must_use]
            pub fn option_groups<G: Into<String>, V: Into<serde_json::Value>, L: Into<String>>(mut self, groups: impl IntoIterator<Item = (G, Vec<(V, L)>)>) -> Self {
                self.options.entries = groups
                    .into_iter()
                    .map(|(group, items)| {
                        $crate::forms::OptionEntry::Group(group.into(), items.into_iter().map(|(value, label)| ($crate::forms::options::value_key(&value.into()), label.into())).collect())
                    })
                    .collect();
                self
            }

            /// A description under some options: `[("draft", "Not visible")]`.
            #[must_use]
            pub fn descriptions<V: Into<serde_json::Value>, L: Into<String>>(mut self, descriptions: impl IntoIterator<Item = (V, L)>) -> Self {
                for (value, text) in descriptions {
                    self.options.descriptions.insert($crate::forms::options::value_key(&value.into()), serde_json::Value::String(text.into()));
                }
                self
            }

            /// An icon on some options: `[("draft", "heroicon-o-pencil")]`.
            #[must_use]
            pub fn icons<V: Into<serde_json::Value>, L: Into<String>>(mut self, icons: impl IntoIterator<Item = (V, L)>) -> Self {
                for (value, icon) in icons {
                    self.options.icons.insert($crate::forms::options::value_key(&value.into()), serde_json::Value::String(icon.into()));
                }
                self
            }

            /// A colour on some options: `[("published", "success")]`.
            #[must_use]
            pub fn colors<V: Into<serde_json::Value>, L: Into<String>>(mut self, colors: impl IntoIterator<Item = (V, L)>) -> Self {
                for (value, color) in colors {
                    self.options.colors.insert($crate::forms::options::value_key(&value.into()), serde_json::Value::String(color.into()));
                }
                self
            }

            /// Options shown but not selectable (and refused when submitted).
            #[must_use]
            pub fn disable_options(mut self, values: impl IntoIterator<Item = impl Into<serde_json::Value>>) -> Self {
                self.options.disabled = values.into_iter().map(|value| $crate::forms::options::value_key(&value.into())).collect();
                self
            }

            /// `disableOptionWhen(fn (string $value) => …)`.
            #[must_use]
            pub fn disable_option_when(mut self, condition: impl Fn(&str) -> bool + Send + Sync + 'static) -> Self {
                self.options.disable_when = Some(std::sync::Arc::new(condition));
                self
            }
        }
    };
}

/// The query of an options search: `search`, and for icon pickers `set` and `page`.
#[derive(Clone, Debug, Default)]
pub struct OptionsQuery {
    pub search: String,
    pub set: Option<String>,
    pub page: usize,
}

/// What a field answers to an options search (`GET _alfakit/schema/options`).
pub enum OptionsSearch {
    /// The field doesn't search.
    Unsupported,
    /// Results computed by the field: `(value, label)`.
    Ready(Vec<(String, String)>),
    /// A response of the field's own shape (icon picker pages).
    Json(serde_json::Value),
    /// Search the resource's data source relationship (`DataSource::options`).
    Relationship { name: String, limit: u64 },
}
