//! `IconPicker`: an icon name chosen from the Lucide set (or Heroicon sets), searched on the
//! server page by page.

use std::sync::Arc;

use laravel::validation::{Field as RuleField, InputValue, Rule, RuleError, ValidationRule};
use serde_json::{Map, Value, json};

use super::base::{FieldBase, truthy};
use super::lucide::LUCIDE;
use super::options::{OptionsQuery, OptionsSearch};
use crate::component::Field;
use crate::record::Record;
use crate::scope::Scope;
use crate::validation::FieldRules;
use crate::{field_common, field_component, field_methods};

/// The message of a value that is not one of the picker's icons.
const INVALID: &str = "forms.icon_picker.invalid";

/// An icon picker.
#[derive(Clone)]
pub struct IconPicker {
    pub(crate) base: FieldBase,
    sets: Option<Vec<String>>,
    searchable: bool,
    grid_columns: u32,
    preview_size: String,
    allow_custom_svg: bool,
    per_page: usize,
    allowed_icons: Option<Vec<String>>,
    excluded_icons: Vec<String>,
}

field_methods!(IconPicker);
field_component!(IconPicker);

fn is_listable(set: &str) -> bool {
    set == "lucide" || (set.len() == 10 && set.starts_with("heroicon-") && matches!(&set[9..], "o" | "s" | "m" | "c"))
}

fn set_label(set: &str) -> String {
    match set {
        "lucide" => "Lucide".into(),
        "heroicon-o" => "Heroicons (outline)".into(),
        "heroicon-s" => "Heroicons (solid)".into(),
        "heroicon-m" => "Heroicons (mini)".into(),
        "heroicon-c" => "Heroicons (micro)".into(),
        other => other.into(),
    }
}

/// The icons of a set: `(value, keywords)`.
fn catalog(set: &str) -> Vec<(String, String)> {
    if set == "lucide" {
        return LUCIDE.iter().map(|(name, aliases)| ((*name).to_owned(), (*aliases).to_owned())).collect();
    }

    if is_listable(set) {
        return crate::icons::HEROICONS.iter().map(|(name, _)| (format!("{set}-{name}"), String::new())).collect();
    }

    Vec::new()
}

impl IconPicker {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            base: FieldBase::choice(name),
            sets: None,
            searchable: true,
            grid_columns: 8,
            preview_size: "md".into(),
            allow_custom_svg: false,
            per_page: 120,
            allowed_icons: None,
            excluded_icons: Vec::new(),
        }
    }

    /// The icon sets offered: `"lucide"` (default), `"heroicon-o"`, `"heroicon-s"`, …
    #[must_use]
    pub fn sets(mut self, sets: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.sets = Some(sets.into_iter().map(Into::into).collect());
        self
    }

    /// Sets `searchable` (searchable).
    #[must_use]
    pub fn searchable(mut self, searchable: bool) -> Self {
        self.searchable = searchable;
        self
    }

    /// Icons per row (1 to 16).
    #[must_use]
    pub fn grid_columns(mut self, columns: u32) -> Self {
        self.grid_columns = columns.clamp(1, 16);
        self
    }

    /// `"sm"`, `"md"` or `"lg"`.
    #[must_use]
    pub fn preview_size(mut self, size: &str) -> Self {
        self.preview_size = if ["sm", "md", "lg"].contains(&size) { size.into() } else { "md".into() };
        self
    }

    /// Accepts pasted SVG markup.
    #[must_use]
    pub fn allow_custom_svg(mut self) -> Self {
        self.allow_custom_svg = true;
        self
    }

    /// Icons per page of search results (1 to 500).
    #[must_use]
    pub fn per_page(mut self, count: usize) -> Self {
        self.per_page = count.clamp(1, 500);
        self
    }

    /// Only these icons.
    #[must_use]
    pub fn allowed_icons(mut self, icons: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.allowed_icons = Some(icons.into_iter().map(Into::into).collect());
        self
    }

    /// Never these icons.
    #[must_use]
    pub fn exclude(mut self, icons: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.excluded_icons = icons.into_iter().map(Into::into).collect();
        self
    }

    fn resolved_sets(&self) -> Vec<String> {
        let sets = self.sets.clone().unwrap_or_else(|| vec!["lucide".into()]);
        let mut unique: Vec<String> = Vec::new();

        for set in sets.into_iter().filter(|set| is_listable(set)) {
            if !unique.contains(&set) {
                unique.push(set);
            }
        }

        unique
    }

    /// The icons offered: `(value, keywords)`.
    fn icons(&self, set: Option<&str>) -> Vec<(String, String)> {
        let mut sets = self.resolved_sets();

        if let Some(set) = set.filter(|set| sets.iter().any(|known| known == set)) {
            sets = vec![set.to_owned()];
        }

        let mut icons: Vec<(String, String)> = match &self.allowed_icons {
            Some(allowed) => {
                let catalog: Vec<(String, String)> = if sets.is_empty() { catalog("lucide") } else { sets.iter().flat_map(|set| catalog(set)).collect() };

                allowed
                    .iter()
                    .filter_map(|name| match catalog.iter().find(|(value, _)| value == name) {
                        Some(found) => Some(found.clone()),
                        None if set.is_none() => Some((name.clone(), String::new())),
                        None => None,
                    })
                    .collect()
            }
            None => {
                let mut all: Vec<(String, String)> = Vec::new();
                for set in &sets {
                    for icon in catalog(set) {
                        if !all.iter().any(|(value, _)| *value == icon.0) {
                            all.push(icon);
                        }
                    }
                }
                all
            }
        };

        icons.retain(|(value, _)| !self.excluded_icons.contains(value));
        icons
    }

    fn is_allowed(&self, value: &str) -> bool {
        if value.trim_start().starts_with('<') {
            return self.allow_custom_svg;
        }

        self.icons(None).iter().any(|(icon, _)| icon == value)
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let selected = match scope.get(self.base.path()) {
            Some(Value::String(value)) if !value.is_empty() => json!({ "value": value, "icon": crate::icons::resolve(value) }),
            _ => Value::Null,
        };
        let props = crate::props![
            ("sets", self.resolved_sets().iter().map(|set| json!({ "key": set, "label": set_label(set) })).collect::<Vec<_>>()),
            ("searchable", self.searchable),
            ("gridColumns", self.grid_columns),
            ("previewSize", &self.preview_size),
            ("allowCustomSvg", truthy(self.allow_custom_svg)),
            ("selected", selected),
        ];

        self.base.to_schema("IconPicker", scope, props)
    }
}

/// Ranks icons for a search as PHP's `IconCatalog::search` does.
fn search(icons: &[(String, String)], search: &str, prefix: Option<&str>) -> Vec<String> {
    let term: String = search.trim().to_lowercase().split([' ', '_', '\t']).filter(|part| !part.is_empty()).collect::<Vec<_>>().join("-");
    let term = term.trim_matches('-').to_owned();

    if term.is_empty() {
        return icons.iter().map(|(value, _)| value.clone()).collect();
    }

    let mut ranked: Vec<(usize, String)> = Vec::new();

    for (value, keywords) in icons {
        let name = prefix
            .and_then(|prefix| value.strip_prefix(&format!("{prefix}-")))
            .or_else(|| value.strip_prefix("lucide-"))
            .or_else(|| value.strip_prefix("heroicon-").map(|rest| rest.get(2..).unwrap_or(rest)))
            .unwrap_or(value);
        let rank = if name == term || *value == term {
            Some(0)
        } else if !keywords.is_empty() && keywords.split(' ').any(|keyword| keyword == term) {
            Some(1)
        } else if name.starts_with(&term) || value.starts_with(&term) {
            Some(2)
        } else if format!("-{name}").contains(&format!("-{term}")) {
            Some(3)
        } else if value.contains(&term) {
            Some(4)
        } else if !keywords.is_empty() && keywords.contains(&term) {
            Some(5)
        } else {
            None
        };

        if let Some(rank) = rank {
            ranked.push((rank, value.clone()));
        }
    }

    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().map(|(_, value)| value).collect()
}

/// The value is one of the picker's icons (the message in the request's language).
struct AllowedIcon(Arc<IconPicker>, String);

impl ValidationRule for AllowedIcon {
    async fn validate(&self, field: &RuleField<'_>) -> Result<(), RuleError> {
        match field.value {
            Some(InputValue::String(value)) if !value.is_empty() && !self.0.is_allowed(value) => Err(field.reject(self.1.as_str())),
            _ => Ok(()),
        }
    }
}

impl Field for IconPicker {
    field_common!();

    fn default_state(&self, _scope: &Scope) -> Value {
        self.base.default_or(Value::Null)
    }

    fn hydrate(&self, record: &Record) -> Value {
        self.base.format(record.get(self.base.path()).cloned().unwrap_or(Value::Null))
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        let value = match value {
            Value::String(text) if !text.trim().is_empty() => json!(text.trim()),
            _ => Value::Null,
        };

        self.base.finish(value)
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        let picker = Arc::new(self.clone());

        self.base.rules_with(scope, |rules| {
            rules.add("string", Rule::string());
            rules.push(Rule::custom(AllowedIcon(picker, scope.t(INVALID))));
        })
    }

    fn search_options(&self, query: &OptionsQuery) -> OptionsSearch {
        let icons = self.icons(query.set.as_deref());
        let values = search(&icons, if self.searchable { &query.search } else { "" }, query.set.as_deref());
        let page = query.page.max(1);
        let slice: Vec<Value> = values.iter().skip((page - 1) * self.per_page).take(self.per_page).map(|value| json!({ "value": value, "icon": crate::icons::resolve(value) })).collect();

        OptionsSearch::Json(json!({ "icons": slice, "page": page, "hasMore": values.len() > page * self.per_page, "total": values.len() }))
    }

    fn option_labels(&self, _values: &[Value]) -> Map<String, Value> {
        Map::new()
    }
}
