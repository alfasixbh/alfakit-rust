//! Editable cells: `ToggleColumn`, `CheckboxColumn`, `TextInputColumn` and `SelectColumn`. The
//! renderer posts a new value to the table's cell endpoint (`_alfakit/table/cell`), which
//! checks it (disabled, rules, options) and saves it through the data source, or through
//! `update_state_using`.

use std::sync::Arc;

use laravel::validation::Rule;
use serde_json::{Map, Value, json};

use super::{Column, ColumnBase, ColumnContext, put};
use crate::column_methods;
use crate::record::Record;
use crate::scope::Scope;
use crate::source::BoxFuture;
use crate::tables::support::{Cell, PerRow, truthy, value_text};

/// A hook around a cell update: `(state, record)`.
pub type StateHook = Arc<dyn Fn(&Value, &Record) + Send + Sync>;

/// Saves a cell's new value instead of the data source: `(record, state)`.
pub type SaveState = Arc<dyn Fn(Record, Value) -> BoxFuture<'static, laravel::Result<()>> + Send + Sync>;

/// How a posted value becomes the saved one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateCast {
    /// `true`/`false` (toggles, checkboxes).
    Boolean,
    /// Text; `""` is `null`; numbers for a `number` input.
    Text { number: bool },
    /// An option's value; `""` is `null`.
    Choice,
}

/// The inline editing of a column.
#[derive(Clone)]
pub struct Editable {
    pub disabled: Option<PerRow<bool>>,
    pub rules: Vec<Arc<dyn Fn() -> Rule + Send + Sync>>,
    pub before: Vec<StateHook>,
    pub after: Vec<StateHook>,
    pub update_using: Option<SaveState>,
    pub cast: StateCast,
}

impl Editable {
    fn new(cast: StateCast) -> Self {
        Self { disabled: None, rules: Vec::new(), before: Vec::new(), after: Vec::new(), update_using: None, cast }
    }

    /// Whether the cell of a record is read-only.
    pub fn is_disabled(&self, cell: &Cell) -> bool {
        self.disabled.as_ref().is_some_and(|disabled| disabled.get(cell))
    }

    /// Disabled for every record (no closure).
    pub fn is_disabled_for_all(&self) -> bool {
        matches!(self.disabled, Some(PerRow::Fixed(true)))
    }

    /// The posted value as it is saved.
    pub fn cast(&self, state: Value) -> Value {
        match self.cast {
            StateCast::Boolean => Value::Bool(truthy(&state)),
            StateCast::Text { .. } | StateCast::Choice if matches!(&state, Value::String(text) if text.is_empty()) => Value::Null,
            StateCast::Text { number: true } => match &state {
                Value::String(text) => match text.trim().parse::<i64>() {
                    Ok(integer) => json!(integer),
                    Err(_) => text.trim().parse::<f64>().ok().and_then(serde_json::Number::from_f64).map_or(state.clone(), Value::Number),
                },
                _ => state,
            },
            _ => state,
        }
    }
}

/// The builder methods of editable columns, on a struct with an `editable: Editable`.
macro_rules! editable_methods {
    ($type:ty) => {
        impl $type {
            /// Read-only for every record.
            #[must_use]
            pub fn disabled(mut self) -> Self {
                self.editable.disabled = Some(PerRow::Fixed(true));
                self
            }

            /// Read-only for the records the condition accepts.
            #[must_use]
            pub fn disabled_when(mut self, condition: impl Fn(&Cell) -> bool + Send + Sync + 'static) -> Self {
                self.editable.disabled = Some(PerRow::Each(Arc::new(condition)));
                self
            }

            /// A validation rule of the new value, e.g. `|| Rule::max(10)`.
            #[must_use]
            pub fn rule(mut self, rule: impl Fn() -> Rule + Send + Sync + 'static) -> Self {
                self.editable.rules.push(Arc::new(rule));
                self
            }

            /// Runs before the value is saved: `(state, record)`.
            #[must_use]
            pub fn before_state_updated(mut self, hook: impl Fn(&Value, &Record) + Send + Sync + 'static) -> Self {
                self.editable.before.push(Arc::new(hook));
                self
            }

            /// Runs after the value is saved: `(state, record)`.
            #[must_use]
            pub fn after_state_updated(mut self, hook: impl Fn(&Value, &Record) + Send + Sync + 'static) -> Self {
                self.editable.after.push(Arc::new(hook));
                self
            }

            /// Saves the value itself instead of updating the column.
            #[must_use]
            pub fn update_state_using(mut self, save: impl Fn(Record, Value) -> BoxFuture<'static, laravel::Result<()>> + Send + Sync + 'static) -> Self {
                self.editable.update_using = Some(Arc::new(save));
                self
            }
        }
    };
}

fn disabled_prop(editable: &Editable, cell: &Cell) -> Map<String, Value> {
    let mut object = Map::new();
    put(&mut object, "disabled", editable.is_disabled(cell).then_some(true));
    object
}

// ---------------------------------------------------------------- ToggleColumn

/// A switch per record, saved as it is flipped.
#[derive(Clone)]
pub struct ToggleColumn {
    pub(crate) base: ColumnBase,
    editable: Editable,
    on_color: Option<String>,
    off_color: Option<String>,
    on_icon: Option<String>,
    off_icon: Option<String>,
}

column_methods!(ToggleColumn);
editable_methods!(ToggleColumn);

impl ToggleColumn {
    pub fn make(name: impl Into<String>) -> Self {
        Self { base: ColumnBase::new(name), editable: Editable::new(StateCast::Boolean), on_color: None, off_color: None, on_icon: None, off_icon: None }
    }

    #[must_use]
    pub fn on_color(mut self, color: impl Into<String>) -> Self {
        self.on_color = Some(color.into());
        self
    }

    #[must_use]
    pub fn off_color(mut self, color: impl Into<String>) -> Self {
        self.off_color = Some(color.into());
        self
    }

    #[must_use]
    pub fn on_icon(mut self, icon: impl Into<String>) -> Self {
        self.on_icon = Some(icon.into());
        self
    }

    #[must_use]
    pub fn off_icon(mut self, icon: impl Into<String>) -> Self {
        self.off_icon = Some(icon.into());
        self
    }
}

impl Column for ToggleColumn {
    fn base(&self) -> &ColumnBase {
        &self.base
    }

    fn kind(&self) -> &str {
        "ToggleColumn"
    }

    fn schema_props(&self, _scope: &Scope, _context: &ColumnContext) -> Map<String, Value> {
        let mut object = Map::new();

        object.insert("editable".into(), json!(true));
        put(&mut object, "onColor", self.on_color.clone());
        put(&mut object, "offColor", self.off_color.clone());
        put(&mut object, "onIcon", self.on_icon.clone());
        put(&mut object, "offIcon", self.off_icon.clone());

        object
    }

    fn format(&self, cell: &Cell) -> Value {
        Value::Bool(truthy(cell.state))
    }

    fn cell_props(&self, cell: &Cell, _context: &ColumnContext) -> Map<String, Value> {
        disabled_prop(&self.editable, cell)
    }

    fn editable(&self) -> Option<&Editable> {
        Some(&self.editable)
    }
}

// ---------------------------------------------------------------- CheckboxColumn

/// A checkbox per record, saved as it is ticked.
#[derive(Clone)]
pub struct CheckboxColumn {
    pub(crate) base: ColumnBase,
    editable: Editable,
}

column_methods!(CheckboxColumn);
editable_methods!(CheckboxColumn);

impl CheckboxColumn {
    pub fn make(name: impl Into<String>) -> Self {
        Self { base: ColumnBase::new(name), editable: Editable::new(StateCast::Boolean) }
    }
}

impl Column for CheckboxColumn {
    fn base(&self) -> &ColumnBase {
        &self.base
    }

    fn kind(&self) -> &str {
        "CheckboxColumn"
    }

    fn schema_props(&self, _scope: &Scope, _context: &ColumnContext) -> Map<String, Value> {
        let mut object = Map::new();
        object.insert("editable".into(), json!(true));
        object
    }

    fn format(&self, cell: &Cell) -> Value {
        Value::Bool(truthy(cell.state))
    }

    fn cell_props(&self, cell: &Cell, _context: &ColumnContext) -> Map<String, Value> {
        disabled_prop(&self.editable, cell)
    }

    fn editable(&self) -> Option<&Editable> {
        Some(&self.editable)
    }
}

// ---------------------------------------------------------------- TextInputColumn

/// A text field per record, saved when it changes.
#[derive(Clone)]
pub struct TextInputColumn {
    pub(crate) base: ColumnBase,
    editable: Editable,
    input_type: String,
    placeholder: Option<String>,
    input_mode: Option<String>,
    step: Option<Value>,
    prefix_icon: Option<String>,
    prefix_icon_color: Option<String>,
    suffix_icon: Option<String>,
    suffix_icon_color: Option<String>,
    prefix: Option<PerRow<Option<String>>>,
    suffix: Option<PerRow<Option<String>>>,
}

column_methods!(TextInputColumn);
editable_methods!(TextInputColumn);

impl TextInputColumn {
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            base: ColumnBase::new(name),
            editable: Editable::new(StateCast::Text { number: false }),
            input_type: "text".into(),
            placeholder: None,
            input_mode: None,
            step: None,
            prefix_icon: None,
            prefix_icon_color: None,
            suffix_icon: None,
            suffix_icon_color: None,
            prefix: None,
            suffix: None,
        }
    }

    /// The input's `type` (`text`, `number`, `email`, …); `number` saves numbers.
    #[must_use]
    pub fn input_type(mut self, input_type: impl Into<String>) -> Self {
        self.input_type = input_type.into();
        self.editable.cast = StateCast::Text { number: self.input_type == "number" };
        self
    }

    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    #[must_use]
    pub fn input_mode(mut self, mode: impl Into<String>) -> Self {
        self.input_mode = Some(mode.into());
        self
    }

    #[must_use]
    pub fn step(mut self, step: impl Into<Value>) -> Self {
        self.step = Some(step.into());
        self
    }

    #[must_use]
    pub fn prefix_icon(mut self, icon: impl Into<String>) -> Self {
        self.prefix_icon = Some(icon.into());
        self
    }

    #[must_use]
    pub fn prefix_icon_color(mut self, color: impl Into<String>) -> Self {
        self.prefix_icon_color = Some(color.into());
        self
    }

    #[must_use]
    pub fn suffix_icon(mut self, icon: impl Into<String>) -> Self {
        self.suffix_icon = Some(icon.into());
        self
    }

    #[must_use]
    pub fn suffix_icon_color(mut self, color: impl Into<String>) -> Self {
        self.suffix_icon_color = Some(color.into());
        self
    }

    #[must_use]
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = Some(PerRow::Fixed(Some(prefix.into())));
        self
    }

    #[must_use]
    pub fn prefix_using(mut self, prefix: impl Fn(&Cell) -> Option<String> + Send + Sync + 'static) -> Self {
        self.prefix = Some(PerRow::Each(Arc::new(prefix)));
        self
    }

    #[must_use]
    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        self.suffix = Some(PerRow::Fixed(Some(suffix.into())));
        self
    }

    #[must_use]
    pub fn suffix_using(mut self, suffix: impl Fn(&Cell) -> Option<String> + Send + Sync + 'static) -> Self {
        self.suffix = Some(PerRow::Each(Arc::new(suffix)));
        self
    }
}

impl Column for TextInputColumn {
    fn base(&self) -> &ColumnBase {
        &self.base
    }

    fn kind(&self) -> &str {
        "TextInputColumn"
    }

    fn schema_props(&self, _scope: &Scope, _context: &ColumnContext) -> Map<String, Value> {
        let mut object = Map::new();

        object.insert("editable".into(), json!(true));
        object.insert("inputType".into(), json!(self.input_type));
        put(&mut object, "placeholder", self.placeholder.clone());
        put(&mut object, "inputMode", self.input_mode.clone());
        put(&mut object, "step", self.step.clone());
        put(&mut object, "prefixIcon", self.prefix_icon.clone());
        put(&mut object, "prefixIconColor", self.prefix_icon_color.clone());
        put(&mut object, "suffixIcon", self.suffix_icon.clone());
        put(&mut object, "suffixIconColor", self.suffix_icon_color.clone());

        object
    }

    fn cell_props(&self, cell: &Cell, _context: &ColumnContext) -> Map<String, Value> {
        let mut object = disabled_prop(&self.editable, cell);
        let affix = |affix: &Option<PerRow<Option<String>>>| affix.as_ref().and_then(|affix| affix.get(cell)).filter(|text| !text.is_empty());

        put(&mut object, "prefix", affix(&self.prefix));
        put(&mut object, "suffix", affix(&self.suffix));

        object
    }

    fn editable(&self) -> Option<&Editable> {
        Some(&self.editable)
    }
}

// ---------------------------------------------------------------- SelectColumn

/// One option of a [`SelectColumn`].
#[derive(Clone, Debug, Default)]
pub struct ColumnOption {
    pub value: String,
    pub label: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub disabled: bool,
}

/// A select per record, saved when another option is chosen.
#[derive(Clone)]
pub struct SelectColumn {
    pub(crate) base: ColumnBase,
    editable: Editable,
    options: Vec<ColumnOption>,
    relationship: Option<String>,
    placeholder: Option<String>,
    selectable_placeholder: bool,
    native: bool,
    searchable_options: bool,
    options_limit: u64,
    allow_options_html: bool,
    ignore_record: bool,
    loading_message: Option<String>,
    no_options_message: Option<String>,
    no_search_results_message: Option<String>,
    search_prompt: Option<String>,
    searching_message: Option<String>,
    options_search_debounce: Option<u64>,
    wrap_option_labels: bool,
}

column_methods!(SelectColumn);
editable_methods!(SelectColumn);

impl SelectColumn {
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            base: ColumnBase::new(name),
            editable: Editable::new(StateCast::Choice),
            options: Vec::new(),
            relationship: None,
            placeholder: None,
            selectable_placeholder: true,
            native: true,
            searchable_options: false,
            options_limit: 50,
            allow_options_html: false,
            ignore_record: false,
            loading_message: None,
            no_options_message: None,
            no_search_results_message: None,
            search_prompt: None,
            searching_message: None,
            options_search_debounce: None,
            wrap_option_labels: true,
        }
    }

    /// `value => label` options: `options([("draft", "Draft"), ("published", "Published")])`.
    #[must_use]
    pub fn options<V: Into<String>, L: Into<String>>(mut self, options: impl IntoIterator<Item = (V, L)>) -> Self {
        self.options = options.into_iter().map(|(value, label)| ColumnOption { value: value.into(), label: label.into(), ..ColumnOption::default() }).collect();
        self
    }

    /// Options with descriptions, icons, colours or disabled ones.
    #[must_use]
    pub fn rich_options(mut self, options: impl IntoIterator<Item = ColumnOption>) -> Self {
        self.options = options.into_iter().collect();
        self
    }

    /// The options of a `belongs_to` relationship of the data source (`category`), loaded with
    /// the page.
    #[must_use]
    pub fn options_relationship(mut self, relation: impl Into<String>) -> Self {
        self.relationship = Some(relation.into());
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

    /// The browser's own select (default) or AlfaKit's combobox (`native(false)`).
    #[must_use]
    pub fn native(mut self, native: bool) -> Self {
        self.native = native;
        self
    }

    /// The combobox searches its options.
    #[must_use]
    pub fn searchable_options(mut self) -> Self {
        self.searchable_options = true;
        self
    }

    #[must_use]
    pub fn options_limit(mut self, limit: u64) -> Self {
        self.options_limit = limit;
        self
    }

    #[must_use]
    pub fn allow_options_html(mut self) -> Self {
        self.allow_options_html = true;
        self
    }

    /// A record can't choose itself (self relationships).
    #[must_use]
    pub fn ignore_record(mut self) -> Self {
        self.ignore_record = true;
        self
    }

    #[must_use]
    pub fn loading_message(mut self, message: impl Into<String>) -> Self {
        self.loading_message = Some(message.into());
        self
    }

    #[must_use]
    pub fn no_options_message(mut self, message: impl Into<String>) -> Self {
        self.no_options_message = Some(message.into());
        self
    }

    #[must_use]
    pub fn no_search_results_message(mut self, message: impl Into<String>) -> Self {
        self.no_search_results_message = Some(message.into());
        self
    }

    #[must_use]
    pub fn search_prompt(mut self, message: impl Into<String>) -> Self {
        self.search_prompt = Some(message.into());
        self
    }

    #[must_use]
    pub fn searching_message(mut self, message: impl Into<String>) -> Self {
        self.searching_message = Some(message.into());
        self
    }

    #[must_use]
    pub fn options_search_debounce(mut self, milliseconds: u64) -> Self {
        self.options_search_debounce = Some(milliseconds);
        self
    }

    #[must_use]
    pub fn wrap_option_labels(mut self, wrap: bool) -> Self {
        self.wrap_option_labels = wrap;
        self
    }

    fn all_options(&self, context: &ColumnContext) -> Vec<ColumnOption> {
        match &self.relationship {
            Some(relation) => context
                .relation_options
                .get(relation)
                .map(|options| options.iter().map(|(value, label)| ColumnOption { value: value_text(value), label: label.clone(), ..ColumnOption::default() }).collect())
                .unwrap_or_default(),
            None => self.options.clone(),
        }
    }
}

impl Column for SelectColumn {
    fn base(&self) -> &ColumnBase {
        &self.base
    }

    fn kind(&self) -> &str {
        "SelectColumn"
    }

    fn schema_props(&self, _scope: &Scope, context: &ColumnContext) -> Map<String, Value> {
        let mut object = Map::new();
        let options: Vec<Value> = self
            .all_options(context)
            .into_iter()
            .map(|option| {
                let mut entry = Map::new();
                entry.insert("value".into(), json!(option.value));
                entry.insert("label".into(), json!(option.label));
                put(&mut entry, "description", option.description);
                put(&mut entry, "icon", option.icon);
                put(&mut entry, "color", option.color);
                put(&mut entry, "disabled", option.disabled.then_some(true));
                Value::Object(entry)
            })
            .collect();

        object.insert("editable".into(), json!(true));
        object.insert("options".into(), Value::Array(options));
        object.insert("selectablePlaceholder".into(), json!(self.selectable_placeholder));
        put(&mut object, "placeholder", self.placeholder.clone());
        put(&mut object, "native", (!self.native).then_some(false));
        put(&mut object, "searchableOptions", self.searchable_options.then_some(true));
        put(&mut object, "optionsLimit", self.searchable_options.then_some(self.options_limit.max(1)));
        put(&mut object, "allowOptionsHtml", (!self.native && self.allow_options_html).then_some(true));
        put(&mut object, "ignoreRecord", self.ignore_record.then_some(true));

        if !self.native {
            put(&mut object, "loadingMessage", self.loading_message.clone());
            put(&mut object, "noOptionsMessage", self.no_options_message.clone());
            put(&mut object, "noSearchResultsMessage", self.no_search_results_message.clone());
            put(&mut object, "searchPrompt", self.search_prompt.clone());
            put(&mut object, "searchingMessage", self.searching_message.clone());
            put(&mut object, "optionsSearchDebounce", self.options_search_debounce);
            put(&mut object, "wrapOptionLabels", (!self.wrap_option_labels).then_some(false));
        }

        object
    }

    fn cell_props(&self, cell: &Cell, _context: &ColumnContext) -> Map<String, Value> {
        disabled_prop(&self.editable, cell)
    }

    fn editable(&self) -> Option<&Editable> {
        Some(&self.editable)
    }

    fn relations_to_preload(&self) -> Vec<String> {
        self.relationship.iter().cloned().collect()
    }

    fn validate_choice(&self, state: &Value, context: &ColumnContext) -> Result<(), String> {
        if crate::tables::support::is_blank(state) {
            return Ok(());
        }

        let text = value_text(state);
        let allowed = self.all_options(context).iter().any(|option| option.value == text && !option.disabled);

        if allowed {
            return Ok(());
        }

        // Laravel's `in` message, in the request's language.
        let template = context.translator.validation_message("in", crate::validation::messages::ValueKind::String).unwrap_or("The selected :attribute is invalid.");

        Err(crate::validation::messages::fill_attribute(template, &self.base.label().to_lowercase()))
    }
}
