//! `Select`: a dropdown of options, static or from a relationship, searchable, single or
//! multiple.

use std::sync::{Arc, RwLock};

use laravel::validation::{Field as RuleField, Rule, RuleError, ValidationRule};
use serde_json::{Map, Value, json};

use super::affixes::Affixes;
use super::base::{FieldBase, truthy};
use super::options::{Details, OptionEntry, Options, OptionsQuery, OptionsSearch, phrase, value_key};
use super::rules::{Count, In, IsArray};
use crate::component::Field;
use crate::record::Record;
use crate::scope::Scope;
use crate::validation::FieldRules;
use crate::{affix_methods, field_common, field_component, field_methods, option_methods};

/// Search results for a typed search: `(value, label)`.
pub type SearchResults = Arc<dyn Fn(&str) -> Vec<(Value, String)> + Send + Sync>;

/// The label of a value that is not among the inline options.
pub type OptionLabel = Arc<dyn Fn(&Value) -> Option<String> + Send + Sync>;

/// A stored list (a JSON array or JSON text of one) as a list.
pub fn to_list(value: Option<&Value>) -> Vec<Value> {
    match value {
        Some(Value::Array(items)) => items.clone(),
        Some(Value::String(text)) if text.trim_start().starts_with('[') => serde_json::from_str::<Vec<Value>>(text).unwrap_or_default(),
        Some(Value::String(text)) if !text.is_empty() => vec![Value::String(text.clone())],
        Some(Value::Null) | None => Vec::new(),
        Some(other) => vec![other.clone()],
    }
}

/// English names of common languages and their own names, for `languages()`.
const LANGUAGES: &[(&str, &str, &str)] = &[
    ("ar", "Arabic", "العربية"),
    ("de", "German", "Deutsch"),
    ("en", "English", "English"),
    ("es", "Spanish", "Español"),
    ("fa", "Persian", "فارسی"),
    ("fr", "French", "Français"),
    ("he", "Hebrew", "עברית"),
    ("hi", "Hindi", "हिन्दी"),
    ("it", "Italian", "Italiano"),
    ("ja", "Japanese", "日本語"),
    ("ko", "Korean", "한국어"),
    ("nl", "Dutch", "Nederlands"),
    ("pl", "Polish", "Polski"),
    ("pt", "Portuguese", "Português"),
    ("ru", "Russian", "Русский"),
    ("tr", "Turkish", "Türkçe"),
    ("uk", "Ukrainian", "Українська"),
    ("ur", "Urdu", "اردو"),
    ("zh", "Chinese", "中文"),
];

/// English names of common currencies, for `currencies()`.
const CURRENCIES: &[(&str, &str)] = &[
    ("AED", "United Arab Emirates Dirham"),
    ("AUD", "Australian Dollar"),
    ("BHD", "Bahraini Dinar"),
    ("CAD", "Canadian Dollar"),
    ("CHF", "Swiss Franc"),
    ("CNY", "Chinese Yuan"),
    ("EUR", "Euro"),
    ("GBP", "British Pound"),
    ("INR", "Indian Rupee"),
    ("JPY", "Japanese Yen"),
    ("KWD", "Kuwaiti Dinar"),
    ("OMR", "Omani Rial"),
    ("PKR", "Pakistani Rupee"),
    ("QAR", "Qatari Riyal"),
    ("SAR", "Saudi Riyal"),
    ("USD", "US Dollar"),
];

/// A dropdown.
#[derive(Clone)]
pub struct Select {
    pub(crate) base: FieldBase,
    pub(crate) affixes: Affixes,
    pub(crate) options: Options,
    relationship: Option<String>,
    loaded: Arc<RwLock<Option<Vec<(Value, String)>>>>,
    preload: bool,
    searchable: bool,
    multiple: bool,
    native: bool,
    boolean: bool,
    selectable_placeholder: bool,
    search_debounce: u64,
    no_search_results_message: Option<String>,
    search_prompt: Option<String>,
    loading_message: Option<String>,
    no_options_message: Option<String>,
    searching_message: Option<String>,
    allow_html: bool,
    wrap_option_labels: bool,
    min_items: Option<usize>,
    max_items: Option<usize>,
    reorderable: bool,
    options_limit: u64,
    search_results: Option<SearchResults>,
    option_label: Option<OptionLabel>,
}

field_methods!(Select);
field_component!(Select);
affix_methods!(Select);
option_methods!(Select);

impl Select {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            base: FieldBase::choice(name),
            affixes: Affixes::default(),
            options: Options::default(),
            relationship: None,
            loaded: Arc::new(RwLock::new(None)),
            preload: false,
            searchable: false,
            multiple: false,
            native: false,
            boolean: false,
            selectable_placeholder: true,
            search_debounce: 300,
            no_search_results_message: None,
            search_prompt: None,
            loading_message: None,
            no_options_message: None,
            searching_message: None,
            allow_html: false,
            wrap_option_labels: true,
            min_items: None,
            max_items: None,
            reorderable: false,
            options_limit: 50,
            search_results: None,
            option_label: None,
        }
    }

    /// Options from a `belongs to` relationship of the resource's data source
    /// (`DataSource::options`), loaded before the form is built (`Form::load_options`).
    #[must_use]
    pub fn relationship(mut self, name: impl Into<String>) -> Self {
        self.relationship = Some(name.into());
        self
    }

    /// `relationship name`.
    pub fn relationship_name(&self) -> Option<&str> {
        self.relationship.as_deref()
    }

    /// With `searchable()`, sends a relationship's options with the form instead of searching
    /// on the server.
    #[must_use]
    pub fn preload(mut self) -> Self {
        self.preload = true;
        self
    }

    /// Sets `searchable` (searchable).
    #[must_use]
    pub fn searchable(mut self) -> Self {
        self.searchable = true;
        self
    }

    /// Sets `multiple` (multiple).
    #[must_use]
    pub fn multiple(mut self) -> Self {
        self.multiple = true;
        self
    }

    /// The browser's own `<select>`.
    #[must_use]
    pub fn native(mut self, native: bool) -> Self {
        self.native = native;
        self
    }

    /// Yes / No options, saved as a boolean.
    #[must_use]
    pub fn boolean(mut self) -> Self {
        self.boolean = true;
        self.options.set([("1", phrase("forms.select.boolean.true")), ("0", phrase("forms.select.boolean.false"))]);
        if self.base.placeholder.is_none() {
            self.base.placeholder = Some("-".into());
        }
        self
    }

    /// Whether the placeholder can be picked to clear the value (default on).
    #[must_use]
    pub fn selectable_placeholder(mut self, selectable: bool) -> Self {
        self.selectable_placeholder = selectable;
        self
    }

    /// Sets `search_debounce` (search debounce).
    #[must_use]
    pub fn search_debounce(mut self, milliseconds: u64) -> Self {
        self.search_debounce = milliseconds;
        self
    }

    /// Sets `no_search_results_message` (no search results message).
    #[must_use]
    pub fn no_search_results_message(mut self, message: impl Into<String>) -> Self {
        self.no_search_results_message = Some(message.into());
        self
    }

    /// Sets `search_prompt` (search prompt).
    #[must_use]
    pub fn search_prompt(mut self, message: impl Into<String>) -> Self {
        self.search_prompt = Some(message.into());
        self
    }

    /// Sets `loading_message` (loading message).
    #[must_use]
    pub fn loading_message(mut self, message: impl Into<String>) -> Self {
        self.loading_message = Some(message.into());
        self
    }

    /// Sets `no_options_message` (no options message).
    #[must_use]
    pub fn no_options_message(mut self, message: impl Into<String>) -> Self {
        self.no_options_message = Some(message.into());
        self
    }

    /// Sets `searching_message` (searching message).
    #[must_use]
    pub fn searching_message(mut self, message: impl Into<String>) -> Self {
        self.searching_message = Some(message.into());
        self
    }

    /// Option labels are HTML.
    #[must_use]
    pub fn allow_html(mut self) -> Self {
        self.allow_html = true;
        self
    }

    /// Sets `wrap_option_labels` (wrap option labels).
    #[must_use]
    pub fn wrap_option_labels(mut self, wrap: bool) -> Self {
        self.wrap_option_labels = wrap;
        self
    }

    /// Sets `min_items` (min items).
    #[must_use]
    pub fn min_items(mut self, count: usize) -> Self {
        self.min_items = Some(count);
        self
    }

    /// Sets `max_items` (max items).
    #[must_use]
    pub fn max_items(mut self, count: usize) -> Self {
        self.max_items = Some(count);
        self
    }

    /// The chosen values of a multiple select can be reordered.
    #[must_use]
    pub fn reorderable(mut self) -> Self {
        self.reorderable = true;
        self
    }

    /// The most search results returned (default 50).
    #[must_use]
    pub fn options_limit(mut self, limit: u64) -> Self {
        self.options_limit = limit;
        self
    }

    /// Results for a typed search (`getSearchResultsUsing`).
    #[must_use]
    pub fn search_results_using(mut self, search: impl Fn(&str) -> Vec<(Value, String)> + Send + Sync + 'static) -> Self {
        self.search_results = Some(Arc::new(search));
        self
    }

    /// The label of a chosen value that is not an inline option (`getOptionLabelUsing`). A
    /// submitted value without a label is refused.
    #[must_use]
    pub fn option_label_using(mut self, label: impl Fn(&Value) -> Option<String> + Send + Sync + 'static) -> Self {
        self.option_label = Some(Arc::new(label));
        self
    }

    /// Language options: `["en", "ar"]` → `English`, `Arabic · العربية`.
    #[must_use]
    pub fn languages(mut self, codes: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let options: Vec<(String, String)> = codes
            .into_iter()
            .map(Into::into)
            .map(|code| {
                let label = match LANGUAGES.iter().find(|(known, _, _)| *known == code) {
                    Some((_, english, native)) if english == native => (*english).to_owned(),
                    Some((_, english, native)) => format!("{english} · {native}"),
                    None => code.clone(),
                };
                (code, label)
            })
            .collect();
        self.options.set(options);
        self
    }

    /// Currency options: `["USD"]` → `US Dollar (USD)`.
    #[must_use]
    pub fn currencies(mut self, codes: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let options: Vec<(String, String)> = codes
            .into_iter()
            .map(Into::into)
            .map(|code| {
                let name = CURRENCIES.iter().find(|(known, _)| *known == code).map_or(code.as_str(), |(_, name)| name);
                (code.clone(), format!("{name} ({code})"))
            })
            .collect();
        self.options.set(options);
        self
    }

    /// Sets the options loaded for a relationship.
    #[must_use]
    pub fn with_options(self, options: Vec<(Value, String)>) -> Self {
        if let Ok(mut loaded) = self.loaded.write() {
            *loaded = Some(options);
        }
        self
    }

    fn relationship_options(&self) -> Option<Vec<(String, String)>> {
        self.relationship.as_ref()?;
        let loaded = self.loaded.read().ok()?;

        loaded.as_ref().map(|options| options.iter().map(|(value, label)| (value_key(value), label.clone())).collect())
    }

    /// The options as the field shows them: a relationship's loaded options or the static ones.
    fn effective_options(&self) -> Options {
        match self.relationship_options() {
            Some(items) => Options { entries: items.into_iter().map(|(value, label)| OptionEntry::Item(value, label)).collect(), ..self.options.clone() },
            None => self.options.clone(),
        }
    }

    fn label_for(&self, options: &Options, value: &Value) -> Option<String> {
        let key = value_key(value);

        options.label_of(&key).or_else(|| self.option_label.as_ref().and_then(|label| label(value)))
    }

    fn selected(&self, scope: &Scope) -> Vec<Value> {
        let value = scope.get(self.base.path()).cloned().unwrap_or(Value::Null);

        if self.multiple {
            to_list(Some(&value))
        } else if value.is_null() {
            Vec::new()
        } else {
            vec![value]
        }
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let options = self.effective_options().localized(scope);
        let remote = self.searchable && ((self.relationship.is_some() && !self.preload) || self.search_results.is_some());
        let selected_labels = self.searchable.then(|| {
            let labels: Map<String, Value> = self.selected(scope).iter().filter_map(|value| self.label_for(&options, value).map(|label| (value_key(value), json!(label)))).collect();

            if labels.is_empty() { json!([]) } else { Value::Object(labels) }
        });

        let mut props = Map::new();
        props.insert("options".into(), if remote { json!([]) } else { options.schema(Details::ALL) });
        props.insert("selectedLabels".into(), selected_labels.unwrap_or(Value::Null));
        props.insert("multiple".into(), truthy(self.multiple));
        props.insert("searchable".into(), truthy(self.searchable));
        props.insert("native".into(), truthy(self.native));
        props.insert("selectablePlaceholder".into(), json!(self.selectable_placeholder));
        props.insert("searchDebounce".into(), if self.searchable { json!(self.search_debounce) } else { Value::Null });
        props.insert("noSearchResultsMessage".into(), json!(self.no_search_results_message));
        props.insert("searchPrompt".into(), json!(self.search_prompt));
        props.insert("loadingMessage".into(), json!(self.loading_message));
        props.insert("noOptionsMessage".into(), json!(self.no_options_message));
        props.insert("searchingMessage".into(), json!(self.searching_message));
        props.insert("allowHtml".into(), truthy(self.allow_html));
        props.insert("wrapOptionLabels".into(), if self.wrap_option_labels { Value::Null } else { json!(false) });
        props.insert("maxItems".into(), json!(self.max_items));
        props.insert("minItems".into(), json!(self.min_items));
        props.insert("reorderable".into(), truthy(self.reorderable));
        self.affixes.extend(&mut props);

        self.base.to_schema("Select", scope, props)
    }
}

/// A value is valid when the field's label lookup knows it (`getOptionLabelUsing`).
struct KnownLabel(OptionLabel);

impl ValidationRule for KnownLabel {
    async fn validate(&self, field: &RuleField<'_>) -> Result<(), RuleError> {
        let value = match field.value {
            Some(laravel::validation::InputValue::String(text)) => json!(text),
            Some(laravel::validation::InputValue::Number(number)) => serde_json::from_str(number.as_str()).unwrap_or(Value::Null),
            _ => return Err(field.reject("The selected :attribute is invalid.")),
        };

        if (self.0)(&value).is_some_and(|label| !label.is_empty()) { Ok(()) } else { Err(field.reject("The selected :attribute is invalid.")) }
    }
}

impl Field for Select {
    field_common!();

    fn default_state(&self, _scope: &Scope) -> Value {
        self.base.default_or(if self.multiple { json!([]) } else { Value::Null })
    }

    fn hydrate(&self, record: &Record) -> Value {
        let value = record.get(self.base.path());

        self.base.format(if self.multiple { Value::Array(to_list(value)) } else { value.cloned().unwrap_or(Value::Null) })
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        let value = if self.multiple {
            Value::Array(to_list(Some(&value)))
        } else {
            match value {
                Value::String(text) if text.is_empty() => Value::Null,
                Value::Null => Value::Null,
                other if self.boolean => json!(super::toggle::to_bool(Some(&other))),
                other => other,
            }
        };

        self.base.finish(value)
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        let options = self.effective_options();

        self.base.rules_with(scope, |rules| {
            if self.multiple {
                rules.add("array", Rule::custom(IsArray));

                if let Some(count) = self.min_items {
                    rules.add(format!("min:{count}"), Rule::custom(Count { count, min: true }));
                }

                if let Some(count) = self.max_items {
                    rules.add(format!("max:{count}"), Rule::custom(Count { count, min: false }));
                }

                // Each chosen value must be an option (PHP lists these per item path).
                if let Some(label) = &self.option_label {
                    rules.push_as("in", Rule::custom(EachKnown(label.clone())));
                } else if self.relationship.is_some() {
                    rules.push_as("exists", Rule::custom(In(options.enabled_values())));
                } else if !options.is_empty() {
                    rules.push_as("in", Rule::custom(In(options.enabled_values())));
                }

                return;
            }

            if self.boolean {
                return;
            }

            if let Some(label) = &self.option_label {
                rules.push_as("in", Rule::custom(KnownLabel(label.clone())));
            } else if self.relationship.is_some() {
                // `exists` on the relationship: the loaded options are the related records.
                rules.push_as("exists", Rule::custom(In(options.enabled_values())));
            } else if !options.is_empty() {
                rules.add(options.in_rule_name(), Rule::custom(In(options.enabled_values())));
            }
        })
    }

    fn options_relationship(&self) -> Option<&str> {
        self.relationship.as_deref()
    }

    fn options_loaded(&self, options: Vec<(Value, String)>) {
        if let Ok(mut loaded) = self.loaded.write() {
            *loaded = Some(options);
        }
    }

    fn search_options(&self, query: &OptionsQuery) -> OptionsSearch {
        let search = query.search.as_str();
        if let Some(results) = &self.search_results {
            return OptionsSearch::Ready(results(search).into_iter().map(|(value, label)| (value_key(&value), label)).collect());
        }

        if let Some(relationship) = &self.relationship {
            return OptionsSearch::Relationship { name: relationship.clone(), limit: self.options_limit };
        }

        let search = search.to_lowercase();

        OptionsSearch::Ready(self.options.flat().into_iter().filter(|(_, label)| label.to_lowercase().contains(&search)).take(self.options_limit as usize).collect())
    }

    fn option_labels(&self, values: &[Value]) -> Map<String, Value> {
        let options = self.effective_options();

        values.iter().filter_map(|value| self.label_for(&options, value).map(|label| (value_key(value), json!(label)))).collect()
    }
}

/// Every item of a list has a label (`getOptionLabelUsing` on a multiple select).
struct EachKnown(OptionLabel);

impl ValidationRule for EachKnown {
    async fn validate(&self, field: &RuleField<'_>) -> Result<(), RuleError> {
        let Some(laravel::validation::InputValue::Array(items)) = field.value else { return Ok(()) };

        for item in items {
            let value = match item {
                laravel::validation::InputValue::String(text) => json!(text),
                laravel::validation::InputValue::Number(number) => serde_json::from_str(number.as_str()).unwrap_or(Value::Null),
                _ => Value::Null,
            };

            if !(self.0)(&value).is_some_and(|label| !label.is_empty()) {
                return Err(field.reject("The selected :attribute is invalid."));
            }
        }

        Ok(())
    }
}
