//! Table filters: `SelectFilter` (options or a relationship, one or many values),
//! `TernaryFilter` (yes / no / all), `TrashedFilter` and `Filter` (a checkbox, a toggle or a
//! form of its own). Each filter has a form (its fields' state paths start with the filter's
//! name: `status.value`), applies [`Constraint`]s to the list query, and shows indicators of
//! what it filters.

use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::columns::{ColumnContext, put};
use super::support::{is_blank, label_from_name, list_items, truthy, validate_bool, value_text};
use crate::component::Component;
use crate::scope::Scope;
use crate::source::{Constraint, ListQuery, Trashed};

/// Translation keys of the filters' UI strings.
pub mod strings {
    pub const SELECT_PLACEHOLDER: &str = "tables.filters.select.placeholder";
    pub const SELECT_EMPTY: &str = "tables.filters.select.empty";
    pub const TERNARY_ALL: &str = "tables.filters.ternary.all";
    pub const TERNARY_TRUE: &str = "tables.filters.ternary.true";
    pub const TERNARY_FALSE: &str = "tables.filters.ternary.false";
    pub const TRASHED_LABEL: &str = "tables.filters.trashed.label";
    pub const TRASHED_WITHOUT: &str = "tables.filters.trashed.without";
    pub const TRASHED_WITH: &str = "tables.filters.trashed.with";
    pub const TRASHED_ONLY: &str = "tables.filters.trashed.only";
}

/// The value of the "None" option of a relationship select filter (`hasEmptyOption()`).
pub const EMPTY_VALUE: &str = "__empty";

/// A filter's state: its form's values (`{"value": "draft"}`).
pub type FilterState = Map<String, Value>;

/// Constraints from a filter's state, replacing the filter's own (`query(fn …)` in PHP).
pub type QueryUsing = Arc<dyn Fn(&FilterState) -> Vec<Constraint> + Send + Sync>;

/// Indicators from a filter's state (`indicateUsing(fn …)`).
pub type IndicateUsing = Arc<dyn Fn(&FilterState) -> Vec<Indicator> + Send + Sync>;

/// One active filter shown above the table, which the user can remove.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Indicator {
    pub label: String,
    /// The form field removing it clears (all of the filter's when `None`).
    pub remove_field: Option<String>,
    pub removable: bool,
}

impl Indicator {
    pub fn make(label: impl Into<String>) -> Self {
        Self { label: label.into(), remove_field: None, removable: true }
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    #[must_use]
    pub fn remove_field(mut self, field: impl Into<String>) -> Self {
        self.remove_field = Some(field.into());
        self
    }

    #[must_use]
    pub fn removable(mut self, removable: bool) -> Self {
        self.removable = removable;
        self
    }
}

/// A table filter.
pub trait TableFilter: Send + Sync + 'static {
    fn base(&self) -> &FilterBase;

    /// `SelectFilter`, `TernaryFilter`, …
    fn kind(&self) -> &str;

    /// The fields of the filter's form, their state paths prefixed with the filter's name.
    fn form(&self, scope: &Scope, context: &ColumnContext) -> Vec<Value>;

    /// Whether the state filters anything.
    fn is_active(&self, state: &FilterState) -> bool {
        state.values().any(|value| match value {
            Value::Array(items) => !items.is_empty(),
            Value::Object(map) => !map.is_empty(),
            other => !matches!(other, Value::Null | Value::Bool(false)) && !matches!(other, Value::String(text) if text.is_empty()),
        })
    }

    /// Applies the filter to the list query (constraints, trashed records).
    fn apply_own(&self, state: &FilterState, query: &mut ListQuery);

    /// Applies what the filter does while it is not active (a ternary's "All" query).
    fn apply_inactive(&self, query: &mut ListQuery) {
        let _ = query;
    }

    /// The indicator of the active filter (`Label: value`).
    fn default_indicator(&self, state: &FilterState, context: &ColumnContext) -> Option<String> {
        let _ = state;
        Some(context.t(&self.base().label()))
    }

    /// Type-specific schema keys.
    fn schema_props(&self) -> Map<String, Value> {
        Map::new()
    }

    /// Relationships whose options must be loaded before rendering.
    fn relations_to_preload(&self) -> Vec<String> {
        Vec::new()
    }

    /// The state with every field of a custom form present (`null` when not given).
    fn complete_state(&self, state: FilterState) -> FilterState {
        state
    }

    // ------------------------------------------------------------ provided

    fn name(&self) -> &str {
        &self.base().name
    }

    fn is_hidden(&self, scope: &Scope) -> bool {
        self.base().hidden.as_ref().is_some_and(|hidden| hidden(scope))
    }

    /// Applies the filter when its state is active: its `query` closure or its own constraints.
    fn apply(&self, state: &FilterState, query: &mut ListQuery) {
        if let Some(base) = &self.base().base_query {
            query.constraints.extend(base(state));
        }

        if !self.is_active(state) {
            return;
        }

        match &self.base().query {
            Some(using) => query.constraints.extend(using(state)),
            None => self.apply_own(state, query),
        }
    }

    fn indicators(&self, state: &FilterState, context: &ColumnContext) -> Vec<Indicator> {
        if !self.is_active(state) {
            return Vec::new();
        }

        match &self.base().indicate_using {
            Some(indicate) => indicate(state),
            None => self.default_indicator(state, context).into_iter().map(Indicator::make).collect(),
        }
    }

    /// The filter in the schema contract.
    fn schema(&self, scope: &Scope, context: &ColumnContext) -> Value {
        let base = self.base();
        let mut object = Map::new();

        object.insert("type".into(), json!(self.kind()));
        object.insert("name".into(), json!(base.name));
        object.insert("label".into(), json!(scope.t(&base.label())));
        put(&mut object, "columnSpan", base.column_span.clone().map(|span| if span.is_object() { span } else { json!({ "default": span }) }));
        put(&mut object, "default", base.default.clone().map(Value::Object));
        object.insert("schema".into(), Value::Array(self.form(scope, context)));

        for (key, value) in self.schema_props() {
            put(&mut object, &key, value);
        }

        Value::Object(object)
    }
}

type ScopeCondition = Arc<dyn Fn(&Scope) -> bool + Send + Sync>;

/// What every filter shares.
#[derive(Clone, Default)]
pub struct FilterBase {
    pub name: String,
    pub label: Option<String>,
    pub default: Option<FilterState>,
    pub column_span: Option<Value>,
    pub hidden: Option<ScopeCondition>,
    pub query: Option<QueryUsing>,
    /// Constraints applied whether the filter is active or not (`baseQuery`).
    pub base_query: Option<QueryUsing>,
    pub indicate_using: Option<IndicateUsing>,
}

impl FilterBase {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), ..Self::default() }
    }

    pub fn label(&self) -> String {
        self.label.clone().unwrap_or_else(|| label_from_name(&self.name))
    }
}

/// The builder methods every filter has, on a struct with a `base: FilterBase`.
macro_rules! filter_methods {
    ($type:ty) => {
        impl $type {
            #[must_use]
            pub fn label(mut self, label: impl Into<String>) -> Self {
                self.base.label = Some(label.into());
                self
            }

            /// The state until the user changes the filters: `default(json!({"value": "draft"}))`.
            #[must_use]
            pub fn default(mut self, state: Value) -> Self {
                self.base.default = match state {
                    Value::Object(state) => Some(state),
                    _ => None,
                };
                self
            }

            /// A span (`2`, `"full"`) or spans per breakpoint.
            #[must_use]
            pub fn column_span(mut self, span: impl Into<Value>) -> Self {
                self.base.column_span = Some(span.into());
                self
            }

            #[must_use]
            pub fn hidden(mut self) -> Self {
                self.base.hidden = Some(Arc::new(|_| true));
                self
            }

            #[must_use]
            pub fn hidden_when(mut self, condition: impl Fn(&Scope) -> bool + Send + Sync + 'static) -> Self {
                self.base.hidden = Some(Arc::new(condition));
                self
            }

            /// Replaces the filter's constraints: `query(|state| vec![Constraint::…])`.
            #[must_use]
            pub fn query(mut self, query: impl Fn(&FilterState) -> Vec<Constraint> + Send + Sync + 'static) -> Self {
                self.base.query = Some(Arc::new(query));
                self
            }

            /// Constraints the list always has, active or not: `base_query(|state| …)`.
            #[must_use]
            pub fn base_query(mut self, query: impl Fn(&FilterState) -> Vec<Constraint> + Send + Sync + 'static) -> Self {
                self.base.base_query = Some(Arc::new(query));
                self
            }

            /// Replaces the filter's indicators.
            #[must_use]
            pub fn indicate_using(mut self, indicate: impl Fn(&FilterState) -> Vec<Indicator> + Send + Sync + 'static) -> Self {
                self.base.indicate_using = Some(Arc::new(indicate));
                self
            }
        }
    };
}

/// The JSON of a `Select` field of a filter's form.
fn select_field(filter: &str, field: &str, label: &str, options: Vec<Value>, placeholder: &str, extra: Map<String, Value>) -> Value {
    let mut object = Map::new();
    let path = format!("{filter}.{field}");

    object.insert("type".into(), json!("Select"));
    object.insert("key".into(), json!(path));
    object.insert("label".into(), json!(label));
    object.insert("options".into(), Value::Array(options));
    object.extend(extra);
    object.insert("selectablePlaceholder".into(), object.get("selectablePlaceholder").cloned().unwrap_or(json!(true)));
    object.insert("name".into(), json!(field));
    object.insert("statePath".into(), json!(path));
    object.insert("placeholder".into(), json!(placeholder));

    Value::Object(object)
}

fn option(value: impl Into<String>, label: impl Into<String>) -> Value {
    json!({ "value": value.into(), "label": label.into() })
}

// ---------------------------------------------------------------- SelectFilter

/// Records whose column (or relationship) is one of the chosen values.
#[derive(Clone)]
pub struct SelectFilter {
    pub(crate) base: FilterBase,
    options: Vec<(String, String)>,
    attribute: Option<String>,
    relationship: Option<String>,
    multiple: bool,
    searchable: bool,
    native: bool,
    preload: bool,
    placeholder: Option<String>,
    selectable_placeholder: bool,
    has_empty_option: bool,
    empty_option_label: Option<String>,
}

filter_methods!(SelectFilter);

impl SelectFilter {
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            base: FilterBase::new(name),
            options: Vec::new(),
            attribute: None,
            relationship: None,
            multiple: false,
            searchable: false,
            native: false,
            preload: false,
            placeholder: None,
            selectable_placeholder: true,
            has_empty_option: false,
            empty_option_label: None,
        }
    }

    /// `options([("draft", "Draft"), ("published", "Published")])`.
    #[must_use]
    pub fn options<V: Into<String>, L: Into<String>>(mut self, options: impl IntoIterator<Item = (V, L)>) -> Self {
        self.options = options.into_iter().map(|(value, label)| (value.into(), label.into())).collect();
        self
    }

    /// The column it filters (default: the filter's name).
    #[must_use]
    pub fn attribute(mut self, attribute: impl Into<String>) -> Self {
        self.attribute = Some(attribute.into());
        self
    }

    /// Filters by a `belongs_to` relationship of the data source, its records as options.
    #[must_use]
    pub fn relationship(mut self, relation: impl Into<String>) -> Self {
        self.relationship = Some(relation.into());
        self
    }

    /// A "None" option for records without the related record.
    #[must_use]
    pub fn has_empty_option(mut self) -> Self {
        self.has_empty_option = true;
        self
    }

    #[must_use]
    pub fn empty_relationship_option_label(mut self, label: impl Into<String>) -> Self {
        self.empty_option_label = Some(label.into());
        self
    }

    /// Several values (`values`), any of which matches.
    #[must_use]
    pub fn multiple(mut self) -> Self {
        self.multiple = true;
        self
    }

    #[must_use]
    pub fn searchable(mut self) -> Self {
        self.searchable = true;
        self
    }

    #[must_use]
    pub fn native(mut self) -> Self {
        self.native = true;
        self
    }

    #[must_use]
    pub fn preload(mut self) -> Self {
        self.preload = true;
        self
    }

    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    #[must_use]
    pub fn selectable_placeholder(mut self, selectable: bool) -> Self {
        self.selectable_placeholder = selectable;
        self
    }

    fn field(&self) -> &'static str {
        if self.multiple { "values" } else { "value" }
    }

    /// The chosen values: scalars only (`?filters[status][value][0][]=x` is not a value).
    fn selected(&self, state: &FilterState) -> Vec<Value> {
        let raw = state.get(self.field()).cloned().unwrap_or(Value::Null);
        let values = if self.multiple { list_items(&raw) } else { vec![raw] };

        values.into_iter().filter(|value| matches!(value, Value::String(_) | Value::Number(_) | Value::Bool(_)) && !is_blank(value)).collect()
    }

    fn all_options(&self, context: &ColumnContext) -> Vec<(String, String)> {
        let mut options = match &self.relationship {
            Some(relation) => context.relation_options.get(relation).map(|options| options.iter().map(|(value, label)| (value_text(value), label.clone())).collect()).unwrap_or_default(),
            None => self.options.clone(),
        };

        if self.relationship.is_some() && self.has_empty_option {
            options.insert(0, (EMPTY_VALUE.to_owned(), self.empty_option_label.clone().unwrap_or_else(|| context.t(strings::SELECT_EMPTY))));
        }

        options
    }
}

impl TableFilter for SelectFilter {
    fn base(&self) -> &FilterBase {
        &self.base
    }

    fn kind(&self) -> &str {
        "SelectFilter"
    }

    fn form(&self, scope: &Scope, context: &ColumnContext) -> Vec<Value> {
        let mut extra = Map::new();

        put(&mut extra, "multiple", self.multiple.then_some(true));
        put(&mut extra, "native", self.native.then_some(true));

        if self.searchable {
            extra.insert("selectedLabels".into(), json!([]));
            extra.insert("searchable".into(), json!(true));
            extra.insert("searchDebounce".into(), json!(300));
        }

        extra.insert("selectablePlaceholder".into(), json!(self.selectable_placeholder));

        let options = self.all_options(context).into_iter().map(|(value, label)| option(value, label)).collect();
        let placeholder = scope.t(self.placeholder.as_deref().unwrap_or(strings::SELECT_PLACEHOLDER));

        vec![select_field(&self.base.name, self.field(), &scope.t(&self.base.label()), options, &placeholder, extra)]
    }

    fn is_active(&self, state: &FilterState) -> bool {
        !self.selected(state).is_empty()
    }

    fn apply_own(&self, state: &FilterState, query: &mut ListQuery) {
        let mut values = self.selected(state);

        if let Some(relation) = &self.relationship {
            let includes_empty = self.has_empty_option && values.iter().any(|value| value_text(value) == EMPTY_VALUE);

            if includes_empty {
                values.retain(|value| value_text(value) != EMPTY_VALUE);
                let mut any = vec![Constraint::Not(Box::new(Constraint::Has(relation.clone(), Vec::new())))];

                if !values.is_empty() {
                    any.push(Constraint::Has(relation.clone(), vec![Constraint::In("id".into(), values)]));
                }

                query.constraints.push(Constraint::Any(any));
            } else {
                query.constraints.push(Constraint::Has(relation.clone(), vec![Constraint::In("id".into(), values)]));
            }

            return;
        }

        let attribute = self.attribute.clone().unwrap_or_else(|| self.base.name.clone());

        query.constraints.push(if self.multiple { Constraint::In(attribute, values) } else { Constraint::Equals(attribute, values.into_iter().next().unwrap_or(Value::Null)) });
    }

    fn default_indicator(&self, state: &FilterState, context: &ColumnContext) -> Option<String> {
        let options = self.all_options(context);
        let labels: Vec<String> = self
            .selected(state)
            .iter()
            .map(|value| {
                let text = value_text(value);
                options.iter().find(|(option, _)| *option == text).map_or(text, |(_, label)| label.clone())
            })
            .collect();

        Some(format!("{}: {}", context.t(&self.base.label()), labels.join(", ")))
    }

    fn schema_props(&self) -> Map<String, Value> {
        let mut object = Map::new();
        put(&mut object, "multiple", self.multiple.then_some(true));
        object
    }

    fn relations_to_preload(&self) -> Vec<String> {
        self.relationship.iter().cloned().collect()
    }
}

// ---------------------------------------------------------------- TernaryFilter

/// Constraints of one ternary choice.
pub type TernaryQuery = Arc<dyn Fn(&mut ListQuery) + Send + Sync>;

/// Yes / no / all: a boolean column, or a nullable one (`nullable()`: filled / blank).
#[derive(Clone)]
pub struct TernaryFilter {
    pub(crate) base: FilterBase,
    kind: &'static str,
    attribute: Option<String>,
    true_label: Option<String>,
    false_label: Option<String>,
    placeholder: Option<String>,
    nullable: bool,
    native: bool,
    true_query: Option<TernaryQuery>,
    false_query: Option<TernaryQuery>,
    blank_query: Option<TernaryQuery>,
}

filter_methods!(TernaryFilter);

impl TernaryFilter {
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            base: FilterBase::new(name),
            kind: "TernaryFilter",
            attribute: None,
            true_label: None,
            false_label: None,
            placeholder: None,
            nullable: false,
            native: false,
            true_query: None,
            false_query: None,
            blank_query: None,
        }
    }

    #[must_use]
    pub fn attribute(mut self, attribute: impl Into<String>) -> Self {
        self.attribute = Some(attribute.into());
        self
    }

    #[must_use]
    pub fn true_label(mut self, label: impl Into<String>) -> Self {
        self.true_label = Some(label.into());
        self
    }

    #[must_use]
    pub fn false_label(mut self, label: impl Into<String>) -> Self {
        self.false_label = Some(label.into());
        self
    }

    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// "Yes" is filled and "No" is blank (`whereNotNull` / `whereNull`).
    #[must_use]
    pub fn nullable(mut self) -> Self {
        self.nullable = true;
        self
    }

    #[must_use]
    pub fn native(mut self) -> Self {
        self.native = true;
        self
    }

    /// What "Yes", "No" and "All" do to the query instead of the column check.
    #[must_use]
    pub fn queries(
        mut self,
        true_query: impl Fn(&mut ListQuery) + Send + Sync + 'static,
        false_query: impl Fn(&mut ListQuery) + Send + Sync + 'static,
        blank_query: Option<TernaryQuery>,
    ) -> Self {
        self.true_query = Some(Arc::new(true_query));
        self.false_query = Some(Arc::new(false_query));
        self.blank_query = blank_query;
        self
    }

    fn true_text(&self, context: &ColumnContext) -> String {
        context.t(self.true_label.as_deref().unwrap_or(strings::TERNARY_TRUE))
    }

    fn false_text(&self, context: &ColumnContext) -> String {
        context.t(self.false_label.as_deref().unwrap_or(strings::TERNARY_FALSE))
    }

    /// Applies "All" (the blank query) when the filter is not active.
    pub fn apply_blank(&self, query: &mut ListQuery) {
        if let Some(blank) = &self.blank_query {
            blank(query);
        }
    }
}

impl TableFilter for TernaryFilter {
    fn base(&self) -> &FilterBase {
        &self.base
    }

    fn kind(&self) -> &str {
        self.kind
    }

    fn form(&self, scope: &Scope, context: &ColumnContext) -> Vec<Value> {
        let mut extra = Map::new();
        put(&mut extra, "native", self.native.then_some(true));
        let placeholder = scope.t(self.placeholder.as_deref().unwrap_or(strings::TERNARY_ALL));

        vec![select_field(&self.base.name, "value", &scope.t(&self.base.label()), vec![option("1", self.true_text(context)), option("0", self.false_text(context))], &placeholder, extra)]
    }

    fn is_active(&self, state: &FilterState) -> bool {
        state.get("value").is_some_and(|value| !is_blank(value))
    }

    fn apply_inactive(&self, query: &mut ListQuery) {
        self.apply_blank(query);
    }

    fn apply_own(&self, state: &FilterState, query: &mut ListQuery) {
        let on = state.get("value").is_some_and(validate_bool);

        if let Some(custom) = if on { &self.true_query } else { &self.false_query } {
            custom(query);
            return;
        }

        let attribute = self.attribute.clone().unwrap_or_else(|| self.base.name.clone());

        query.constraints.push(match (self.nullable, on) {
            (true, true) => Constraint::NotNull(attribute),
            (true, false) => Constraint::Null(attribute),
            (false, on) => Constraint::Equals(attribute, Value::Bool(on)),
        });
    }

    fn default_indicator(&self, state: &FilterState, context: &ColumnContext) -> Option<String> {
        let on = state.get("value").is_some_and(validate_bool);

        Some(format!("{}: {}", context.t(&self.base.label()), if on { self.true_text(context) } else { self.false_text(context) }))
    }
}

/// Deleted records: without (default), with, or only them.
pub struct TrashedFilter;

impl TrashedFilter {
    /// A `TernaryFilter` named `trashed` over the data source's soft deletes.
    #[allow(clippy::new_ret_no_self)]
    pub fn make() -> TernaryFilter {
        Self::named("trashed")
    }

    /// The same, under another name.
    pub fn named(name: impl Into<String>) -> TernaryFilter {
        let mut filter = TernaryFilter::make(name)
            .label(strings::TRASHED_LABEL)
            .placeholder(strings::TRASHED_WITHOUT)
            .true_label(strings::TRASHED_WITH)
            .false_label(strings::TRASHED_ONLY)
            .queries(|query| query.with_trashed = Trashed::With, |query| query.with_trashed = Trashed::Only, Some(Arc::new(|query: &mut ListQuery| query.with_trashed = Trashed::Without)));

        filter.kind = "TrashedFilter";
        filter
    }
}

// ---------------------------------------------------------------- Filter

/// A filter with a checkbox (default), a toggle, or a form of its own; what it does to the
/// query is given with `query(|state| …)`.
pub struct Filter {
    pub(crate) base: FilterBase,
    toggle: bool,
    form: Option<Vec<Box<dyn Component>>>,
}

filter_methods!(Filter);

impl Filter {
    pub fn make(name: impl Into<String>) -> Self {
        Self { base: FilterBase::new(name), toggle: false, form: None }
    }

    /// A toggle instead of a checkbox.
    #[must_use]
    pub fn toggle(mut self) -> Self {
        self.toggle = true;
        self
    }

    #[must_use]
    pub fn checkbox(mut self) -> Self {
        self.toggle = false;
        self
    }

    /// A form of its own: `form(schema![DatePicker::make("from"), …])`. Its state is the
    /// fields' values, under the filter's name in the query string.
    #[must_use]
    pub fn form(mut self, components: Vec<Box<dyn Component>>) -> Self {
        self.form = Some(components);
        self
    }

    fn field_names(&self, scope: &Scope) -> Vec<String> {
        self.form.as_ref().map(|components| crate::component::fields(components, scope).iter().map(|field| field.state_path().split('.').next().unwrap_or_default().to_owned()).collect()).unwrap_or_default()
    }
}

/// Prefixes every `statePath` and field `key` of a schema with the filter's name.
fn prefix_paths(value: Value, prefix: &str) -> Value {
    match value {
        Value::Object(map) => {
            let has_state = map.contains_key("statePath");

            Value::Object(
                map.into_iter()
                    .map(|(key, item)| match (key.as_str(), item) {
                        ("statePath", Value::String(path)) => (key, Value::String(format!("{prefix}.{path}"))),
                        ("key", Value::String(path)) if has_state => (key, Value::String(format!("{prefix}.{path}"))),
                        (_, item) => (key, prefix_paths(item, prefix)),
                    })
                    .collect(),
            )
        }
        Value::Array(items) => Value::Array(items.into_iter().map(|item| prefix_paths(item, prefix)).collect()),
        other => other,
    }
}

impl TableFilter for Filter {
    fn base(&self) -> &FilterBase {
        &self.base
    }

    fn kind(&self) -> &str {
        "Filter"
    }

    fn form(&self, scope: &Scope, _context: &ColumnContext) -> Vec<Value> {
        match &self.form {
            Some(components) => crate::component::schemas(components, scope).into_iter().map(|schema| prefix_paths(schema, &self.base.name)).collect(),
            None => {
                let path = format!("{}.isActive", self.base.name);

                vec![json!({
                    "type": if self.toggle { "Toggle" } else { "Checkbox" },
                    "key": path,
                    "label": scope.t(&self.base.label()),
                    "inline": true,
                    "name": "isActive",
                    "statePath": path,
                })]
            }
        }
    }

    fn is_active(&self, state: &FilterState) -> bool {
        if self.form.is_none() {
            return state.get("isActive").is_some_and(truthy);
        }

        state.values().any(|value| match value {
            Value::Array(items) => !items.is_empty(),
            Value::Object(map) => !map.is_empty(),
            other => !matches!(other, Value::Null | Value::Bool(false)) && !matches!(other, Value::String(text) if text.is_empty()),
        })
    }

    fn apply_own(&self, _state: &FilterState, _query: &mut ListQuery) {}

    fn complete_state(&self, mut state: FilterState) -> FilterState {
        let scope = Scope::new("", Default::default());

        for name in self.field_names(&scope) {
            state.entry(name).or_insert(Value::Null);
        }

        state
    }
}
