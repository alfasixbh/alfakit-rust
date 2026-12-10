//! `Radio`, `CheckboxList` and `ToggleButtons`: options shown all at once.

use laravel::validation::Rule;
use serde_json::{Map, Value, json};

use super::base::{FieldBase, truthy};
use super::options::{Details, Options, phrase, value_key};
use super::rules::{Boolean, In, IsArray};
use super::select::to_list;
use crate::component::Field;
use crate::record::Record;
use crate::scope::Scope;
use crate::validation::FieldRules;
use crate::{field_common, field_component, field_methods, option_methods};

/// Yes / No options: the given labels, else AlfaKit's (`forms.select.boolean.*`, translated
/// for the request).
fn yes_no(yes: Option<&str>, no: Option<&str>) -> Options {
    let mut options = Options::default();
    options.set([("1", yes.map_or_else(|| phrase("forms.select.boolean.true"), str::to_owned)), ("0", no.map_or_else(|| phrase("forms.select.boolean.false"), str::to_owned))]);
    options
}

fn single_dehydrate(value: Value, boolean: bool) -> Value {
    match value {
        Value::Null => Value::Null,
        Value::String(text) if text.is_empty() => Value::Null,
        other if boolean => json!(super::toggle::to_bool(Some(&other))),
        other => other,
    }
}

fn hydrate_single(value: Option<&Value>, boolean: bool) -> Value {
    match value {
        None | Some(Value::Null) => Value::Null,
        // A stored boolean shows as its option's value.
        Some(value) if boolean => json!(if super::toggle::to_bool(Some(value)) { "1" } else { "0" }),
        Some(value) => value.clone(),
    }
}

// ---------------------------------------------------------------- Radio

/// Radio buttons.
#[derive(Clone)]
pub struct Radio {
    pub(crate) base: FieldBase,
    pub(crate) options: Options,
    inline: bool,
    boolean: bool,
}

field_methods!(Radio);
field_component!(Radio);
option_methods!(Radio);

impl Radio {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self { base: FieldBase::choice(name), options: Options::default(), inline: false, boolean: false }
    }

    /// The options side by side.
    #[must_use]
    pub fn inline(mut self) -> Self {
        self.inline = true;
        self
    }

    /// Yes / No, saved as a boolean; `boolean_labels("On", "Off")` renames them.
    #[must_use]
    pub fn boolean(mut self) -> Self {
        self.boolean = true;
        self.options.entries = yes_no(None, None).entries;
        self
    }

    /// Sets `boolean_labels` (boolean labels).
    #[must_use]
    pub fn boolean_labels(mut self, yes: &str, no: &str) -> Self {
        self.boolean = true;
        self.options.entries = yes_no(Some(yes), Some(no)).entries;
        self
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let props = crate::props![("options", self.options.localized(scope).schema(Details::ALL)), ("inline", truthy(self.inline))];

        self.base.to_schema("Radio", scope, props)
    }
}

impl Field for Radio {
    field_common!();

    fn default_state(&self, _scope: &Scope) -> Value {
        self.base.default_or(Value::Null)
    }

    fn hydrate(&self, record: &Record) -> Value {
        self.base.format(hydrate_single(record.get(self.base.path()), self.boolean))
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        self.base.finish(single_dehydrate(value, self.boolean))
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        self.base.rules_with(scope, |rules| {
            if !self.options.is_empty() {
                rules.add(self.options.in_rule_name(), Rule::custom(In(self.options.enabled_values())));
            }
        })
    }
}

// ---------------------------------------------------------------- CheckboxList

/// A list of checkboxes; its state is the list of checked values.
#[derive(Clone)]
pub struct CheckboxList {
    pub(crate) base: FieldBase,
    pub(crate) options: Options,
    searchable: bool,
    no_search_results_message: Option<String>,
    search_prompt: Option<String>,
    search_debounce: Option<u64>,
    bulk_toggleable: bool,
    inline: bool,
    grid_columns: Option<u32>,
    grid_direction: Option<String>,
    allow_html: bool,
    select_all_label: Option<String>,
    deselect_all_label: Option<String>,
}

field_methods!(CheckboxList);
field_component!(CheckboxList);
option_methods!(CheckboxList);

impl CheckboxList {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            base: FieldBase::choice(name),
            options: Options::default(),
            searchable: false,
            no_search_results_message: None,
            search_prompt: None,
            search_debounce: None,
            bulk_toggleable: false,
            inline: false,
            grid_columns: None,
            grid_direction: None,
            allow_html: false,
            select_all_label: None,
            deselect_all_label: None,
        }
    }

    /// A search box that filters the options in the browser.
    #[must_use]
    pub fn searchable(mut self) -> Self {
        self.searchable = true;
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

    /// Sets `search_debounce` (search debounce).
    #[must_use]
    pub fn search_debounce(mut self, milliseconds: u64) -> Self {
        self.search_debounce = Some(milliseconds);
        self
    }

    /// "Select all" / "Deselect all" links.
    #[must_use]
    pub fn bulk_toggleable(mut self) -> Self {
        self.bulk_toggleable = true;
        self
    }

    /// The label of the "Select all" link.
    #[must_use]
    pub fn select_all_label(mut self, label: impl Into<String>) -> Self {
        self.select_all_label = Some(label.into());
        self
    }

    /// The label of the "Deselect all" link.
    #[must_use]
    pub fn deselect_all_label(mut self, label: impl Into<String>) -> Self {
        self.deselect_all_label = Some(label.into());
        self
    }

    /// Sets `inline` (inline).
    #[must_use]
    pub fn inline(mut self) -> Self {
        self.inline = true;
        self
    }

    /// The options in a grid of `columns`.
    #[must_use]
    pub fn columns(self, columns: u32) -> Self {
        self.grid_columns(columns)
    }

    /// Sets `grid_columns` (grid columns).
    #[must_use]
    pub fn grid_columns(mut self, columns: u32) -> Self {
        self.grid_columns = Some(columns);
        self
    }

    /// `"row"` or `"column"`.
    #[must_use]
    pub fn grid_direction(mut self, direction: impl Into<String>) -> Self {
        self.grid_direction = Some(direction.into());
        self
    }

    /// Sets `allow_html` (allow html).
    #[must_use]
    pub fn allow_html(mut self) -> Self {
        self.allow_html = true;
        self
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let props = crate::props![
            ("options", self.options.localized(scope).schema(Details { descriptions: true, icons: false, colors: false })),
            ("searchable", truthy(self.searchable)),
            ("noSearchResultsMessage", &self.no_search_results_message),
            ("searchPrompt", &self.search_prompt),
            ("searchDebounce", self.search_debounce),
            ("bulkToggleable", truthy(self.bulk_toggleable)),
            ("inline", truthy(self.inline)),
            ("gridColumns", self.grid_columns),
            ("gridDirection", &self.grid_direction),
            ("allowHtml", truthy(self.allow_html)),
            ("selectAllAction", self.select_all_label.as_ref().map(|label| json!({ "label": label }))),
            ("deselectAllAction", self.deselect_all_label.as_ref().map(|label| json!({ "label": label }))),
        ];

        self.base.to_schema("CheckboxList", scope, props)
    }
}

impl Field for CheckboxList {
    field_common!();

    fn default_state(&self, _scope: &Scope) -> Value {
        self.base.default_or(json!([]))
    }

    fn hydrate(&self, record: &Record) -> Value {
        self.base.format(Value::Array(to_list(record.get(self.base.path()))))
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        self.base.finish(Value::Array(to_list(Some(&value))))
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        self.base.rules_with(scope, |rules| {
            rules.add("array", Rule::custom(IsArray));

            // Each checked value must be an enabled option (PHP lists these per item path).
            if !self.options.is_empty() {
                rules.push_as("in", Rule::custom(In(self.options.enabled_values())));
            }
        })
    }
}

// ---------------------------------------------------------------- ToggleButtons

/// Options as a row of buttons.
#[derive(Clone)]
pub struct ToggleButtons {
    pub(crate) base: FieldBase,
    pub(crate) options: Options,
    multiple: bool,
    inline: bool,
    grouped: bool,
    boolean: bool,
    icons_only: bool,
    tooltips: Map<String, Value>,
    size: Option<String>,
    full_width: bool,
    grid_columns: Option<u32>,
    grid_direction: Option<String>,
}

field_methods!(ToggleButtons);
field_component!(ToggleButtons);
option_methods!(ToggleButtons);

impl ToggleButtons {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            base: FieldBase::choice(name),
            options: Options::default(),
            multiple: false,
            inline: false,
            grouped: false,
            boolean: false,
            icons_only: false,
            tooltips: Map::new(),
            size: None,
            full_width: false,
            grid_columns: None,
            grid_direction: None,
        }
    }

    /// Several buttons can be on; the state is a list.
    #[must_use]
    pub fn multiple(mut self) -> Self {
        self.multiple = true;
        self
    }

    /// Sets `inline` (inline).
    #[must_use]
    pub fn inline(mut self) -> Self {
        self.inline = true;
        self
    }

    /// The buttons joined in one group.
    #[must_use]
    pub fn grouped(mut self) -> Self {
        self.grouped = true;
        self
    }

    /// Yes / No buttons (green check, red cross), saved as a boolean.
    #[must_use]
    pub fn boolean(mut self) -> Self {
        self.boolean = true;
        self.options.entries = yes_no(None, None).entries;
        self
    }

    /// Sets `boolean_labels` (boolean labels).
    #[must_use]
    pub fn boolean_labels(mut self, yes: &str, no: &str) -> Self {
        self.boolean = true;
        self.options.entries = yes_no(Some(yes), Some(no)).entries;
        self
    }

    /// Only the icons show (`hiddenButtonLabels()`).
    #[must_use]
    pub fn hidden_button_labels(mut self) -> Self {
        self.icons_only = true;
        self
    }

    /// A tooltip on some buttons: `[("draft", "Not visible")]`.
    #[must_use]
    pub fn tooltips<V: Into<Value>, L: Into<String>>(mut self, tooltips: impl IntoIterator<Item = (V, L)>) -> Self {
        for (value, text) in tooltips {
            self.tooltips.insert(value_key(&value.into()), Value::String(text.into()));
        }
        self
    }

    /// `"xs"`, `"sm"`, `"md"`, `"lg"`.
    #[must_use]
    pub fn size(mut self, size: impl Into<String>) -> Self {
        self.size = Some(size.into());
        self
    }

    /// Sets `full_width` (full width).
    #[must_use]
    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    /// The buttons in a grid of `columns`.
    #[must_use]
    pub fn columns(mut self, columns: u32) -> Self {
        self.grid_columns = Some(columns);
        self
    }

    /// `"row"` or `"column"`.
    #[must_use]
    pub fn grid_direction(mut self, direction: impl Into<String>) -> Self {
        self.grid_direction = Some(direction.into());
        self
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let mut options = self.options.localized(scope).schema(Details { descriptions: false, icons: true, colors: true });

        if self.boolean
            && let Value::Array(items) = &mut options
        {
            for item in items.iter_mut() {
                let (color, icon) = match item["value"].as_str() {
                    Some("1") => ("success", "check"),
                    Some("0") => ("danger", "x"),
                    _ => continue,
                };
                let mut with_defaults = Map::new();
                with_defaults.insert("color".into(), json!(color));
                with_defaults.insert("icon".into(), json!(icon));
                if let Value::Object(own) = item.take() {
                    with_defaults.extend(own);
                }
                *item = Value::Object(with_defaults);
            }
        }

        let props = crate::props![
            ("options", options),
            ("multiple", truthy(self.multiple)),
            ("inline", truthy(self.grouped || self.inline)),
            ("grouped", truthy(self.grouped)),
            ("boolean", truthy(self.boolean)),
            ("iconsOnly", truthy(self.icons_only)),
            ("tooltips", if self.tooltips.is_empty() { Value::Null } else { Value::Object(self.tooltips.clone()) }),
            ("size", &self.size),
            ("fullWidth", truthy(self.full_width)),
            ("gridColumns", self.grid_columns),
            ("gridDirection", &self.grid_direction),
        ];

        self.base.to_schema("ToggleButtons", scope, props)
    }
}

impl Field for ToggleButtons {
    field_common!();

    fn default_state(&self, _scope: &Scope) -> Value {
        self.base.default_or(if self.multiple { json!([]) } else { Value::Null })
    }

    fn hydrate(&self, record: &Record) -> Value {
        let value = record.get(self.base.path());

        self.base.format(if self.multiple { Value::Array(to_list(value)) } else { hydrate_single(value, self.boolean) })
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        self.base.finish(if self.multiple { Value::Array(to_list(Some(&value))) } else { single_dehydrate(value, self.boolean) })
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        self.base.rules_with(scope, |rules| {
            if self.multiple {
                rules.add("array", Rule::custom(IsArray));
                if !self.options.is_empty() {
                    rules.push_as("in", Rule::custom(In(self.options.enabled_values())));
                }
            } else if self.boolean {
                rules.add("boolean", Rule::custom(Boolean));
            } else if !self.options.is_empty() {
                rules.add(self.options.in_rule_name(), Rule::custom(In(self.options.enabled_values())));
            }
        })
    }
}
