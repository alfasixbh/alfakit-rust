//! Tables: columns over a data source's records, with search, filters, sort, pagination,
//! grouping, summaries, selection and actions. [`Table::render`] reads the records for a
//! [`TableState`] through a [`DataSource`] and returns the table in AlfaKit's schema
//! contract (`TableSchema`), the JSON the PHP package's `Table::toSchema()` sends.
//!
//! Column names only reach SQL when a column, filter, group or the table declares them; the
//! request only picks among them.

mod columns;
pub mod filters;
pub mod format;
mod state;
pub mod summarizers;
pub mod support;

pub use crate::actions::{BulkAction, BulkActionGroup};
pub use columns::{
    CheckboxColumn, ColorColumn, Column, ColumnBase, ColumnContext, ColumnOption, Editable, IconColumn, ImageColumn, SelectColumn, StateCast, TextColumn, TextInputColumn, ToggleColumn, record_state,
};
pub use filters::{Filter, FilterState, Indicator, SelectFilter, TableFilter, TernaryFilter, TrashedFilter};
pub use state::TableState;
pub use summarizers::{Average, Count, Range, Sum, Summarizer};
pub use support::{Cell, PerRow, RowLoop};

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde_json::{Map, Value, json};

use self::columns::put;
use self::support::{label_from_name, md5_hex, php_json, php_lists, pluralize, safe_url, value_text};
use crate::actions::{ActionContext, ActionItem, ActionOwner, schemas};
use crate::record::Record;
use crate::scope::Scope;
use crate::source::{Aggregate, Constraint, DataSource, ListQuery, Paginated};

/// The most options a searchable filter's search answers with (a `Select`'s default limit).
const FILTER_OPTIONS_LIMIT: usize = 50;

/// Translation keys of the tables' UI strings.
pub mod strings {
    pub const RECORD: &str = "tables.record";
    pub const RECORDS: &str = "tables.records";
    pub const SEARCH_PLACEHOLDER: &str = "tables.search.placeholder";
    /// `No :label`.
    pub const EMPTY_HEADING: &str = "tables.empty.heading";
    pub const GROUP_EMPTY: &str = "tables.grouping.empty";
}

type RecordFn<T> = Arc<dyn Fn(&Record) -> T + Send + Sync>;

/// A way to group the rows of a table: by a column (or `author.name`), with a label.
#[derive(Clone)]
pub struct Group {
    pub column: String,
    pub label: Option<String>,
    pub collapsible: bool,
}

impl Group {
    pub fn make(column: impl Into<String>) -> Self {
        Self { column: column.into(), label: None, collapsible: false }
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[must_use]
    pub fn collapsible(mut self) -> Self {
        self.collapsible = true;
        self
    }

    pub fn label_text(&self) -> String {
        self.label.clone().unwrap_or_else(|| label_from_name(&self.column))
    }

    /// The group of a record (`""` without a value).
    pub fn key_of(&self, record: &Record) -> String {
        value_text(&record_state(record, &self.column))
    }
}

impl From<&str> for Group {
    fn from(column: &str) -> Self {
        Self::make(column)
    }
}

/// Where the reorder handle's column is and how records are numbered.
#[derive(Clone, Debug)]
pub struct Reorder {
    pub column: String,
    pub descending: bool,
}

/// Which parts of the state persist in the session.
#[derive(Clone, Copy, Debug, Default)]
pub struct Persistence {
    pub filters: Option<bool>,
    pub search: Option<bool>,
    pub column_searches: Option<bool>,
    pub sort: Option<bool>,
    pub per_page: Option<bool>,
    pub columns: Option<bool>,
    pub group: Option<bool>,
    pub all: bool,
}

/// A table: what a list page shows.
pub struct Table {
    pub(crate) columns: Vec<Box<dyn Column>>,
    pub(crate) filters: Vec<Box<dyn TableFilter>>,
    pub(crate) record_actions: Vec<ActionItem>,
    pub(crate) record_actions_position: String,
    pub(crate) header_actions: Vec<ActionItem>,
    pub(crate) bulk_actions: Vec<ActionItem>,
    pub(crate) empty_state_actions: Vec<ActionItem>,
    /// What the table's actions belong to: labels, form, URLs and authorisation of the page's
    /// resource (set by the page that shows the table).
    pub(crate) action_owner: Option<Arc<ActionOwner>>,
    pub(crate) constraints: Vec<Constraint>,
    heading: Option<String>,
    description: Option<String>,
    pub(crate) model_label: Option<String>,
    pub(crate) plural_model_label: Option<String>,
    default_sort: Option<(String, bool)>,
    default_key_sort: bool,
    default_sort_option_label: Option<String>,
    paginated: bool,
    page_options: Vec<Value>,
    default_page_option: Option<Value>,
    search_placeholder: Option<String>,
    search_debounce: u64,
    search_on_blur: bool,
    searchable: Option<bool>,
    search_attributes: Vec<String>,
    split_search_terms: bool,
    split_individual_search_terms: bool,
    filters_layout: String,
    filters_form_columns: Option<Value>,
    filters_form_width: Option<String>,
    filters_form_max_height: Option<String>,
    hidden_filter_indicators: bool,
    defer_filters: bool,
    filters_reset_action_position: Option<String>,
    striped: bool,
    stacked_on_mobile: bool,
    polling_interval: Option<String>,
    defer_loading: bool,
    loading_skeleton: bool,
    extreme_pagination_links: bool,
    pub(crate) record_url: Option<RecordFn<Option<String>>>,
    open_record_url_in_new_tab: bool,
    record_action: Option<String>,
    record_classes: Option<RecordFn<Option<String>>>,
    selectable: Option<bool>,
    max_selectable_records: Option<u64>,
    select_current_page_only: bool,
    record_selectable: Option<RecordFn<bool>>,
    deselect_all_records_when_filtered: bool,
    pub(crate) reorder: Option<Reorder>,
    paginated_while_reordering: bool,
    reorderable_columns: bool,
    empty_state_heading: Option<String>,
    empty_state_description: Option<String>,
    empty_state_icon: Option<String>,
    groups: Vec<Group>,
    default_group: Option<(String, Option<bool>)>,
    grouping_settings_hidden: bool,
    grouping_direction_setting_hidden: bool,
    collapsed_groups_by_default: bool,
    page_summary: bool,
    all_table_summary: bool,
    pub(crate) persistence: Persistence,
    query_string_identifier: Option<String>,
    column_manager_columns: Option<Value>,
    column_manager_layout: Option<String>,
    virtualize_threshold: Option<u64>,
    column_order: Vec<String>,
}

impl Default for Table {
    fn default() -> Self {
        Self {
            columns: Vec::new(),
            filters: Vec::new(),
            record_actions: Vec::new(),
            record_actions_position: "after-columns".into(),
            header_actions: Vec::new(),
            bulk_actions: Vec::new(),
            empty_state_actions: Vec::new(),
            action_owner: None,
            constraints: Vec::new(),
            heading: None,
            description: None,
            model_label: None,
            plural_model_label: None,
            default_sort: None,
            default_key_sort: true,
            default_sort_option_label: None,
            paginated: true,
            page_options: vec![json!(10), json!(25), json!(50), json!(100)],
            default_page_option: None,
            search_placeholder: None,
            search_debounce: 500,
            search_on_blur: false,
            searchable: None,
            search_attributes: Vec::new(),
            split_search_terms: true,
            split_individual_search_terms: false,
            filters_layout: "dropdown".into(),
            filters_form_columns: None,
            filters_form_width: None,
            filters_form_max_height: None,
            hidden_filter_indicators: false,
            defer_filters: false,
            filters_reset_action_position: None,
            striped: false,
            stacked_on_mobile: false,
            polling_interval: None,
            defer_loading: false,
            loading_skeleton: false,
            extreme_pagination_links: false,
            record_url: None,
            open_record_url_in_new_tab: false,
            record_action: None,
            record_classes: None,
            selectable: None,
            max_selectable_records: None,
            select_current_page_only: false,
            record_selectable: None,
            deselect_all_records_when_filtered: true,
            reorder: None,
            paginated_while_reordering: false,
            reorderable_columns: false,
            empty_state_heading: None,
            empty_state_description: None,
            empty_state_icon: None,
            groups: Vec::new(),
            default_group: None,
            grouping_settings_hidden: false,
            grouping_direction_setting_hidden: false,
            collapsed_groups_by_default: false,
            page_summary: true,
            all_table_summary: true,
            persistence: Persistence::default(),
            query_string_identifier: None,
            column_manager_columns: None,
            column_manager_layout: None,
            virtualize_threshold: Some(50),
            column_order: Vec::new(),
        }
    }
}

impl Table {
    pub fn new() -> Self {
        Self::default()
    }

    // ------------------------------------------------------------ columns and filters

    #[must_use]
    pub fn columns(mut self, columns: Vec<Box<dyn Column>>) -> Self {
        self.columns = columns;
        self
    }

    #[must_use]
    pub fn push_columns(mut self, columns: Vec<Box<dyn Column>>) -> Self {
        self.columns.extend(columns);
        self
    }

    /// `filters(filters![SelectFilter::make("status").options(…), TernaryFilter::make("is_published")])`.
    #[must_use]
    pub fn filters(mut self, filters: Vec<Box<dyn TableFilter>>) -> Self {
        self.filters = filters;
        self
    }

    #[must_use]
    pub fn push_filters(mut self, filters: Vec<Box<dyn TableFilter>>) -> Self {
        self.filters.extend(filters);
        self
    }

    /// `dropdown` (default), `modal`, `above-content`, `above-content-collapsible`,
    /// `below-content`, `before-content`, `before-content-collapsible`, `after-content`,
    /// `after-content-collapsible`.
    #[must_use]
    pub fn filters_layout(mut self, layout: impl Into<String>) -> Self {
        self.filters_layout = layout.into();
        self
    }

    /// `2` (from `lg`) or columns per breakpoint (`json!({"sm": 2, "xl": 3})`).
    #[must_use]
    pub fn filters_form_columns(mut self, columns: impl Into<Value>) -> Self {
        let columns = columns.into();
        self.filters_form_columns = Some(if columns.is_object() { columns } else { json!({ "default": 1, "lg": columns }) });
        self
    }

    /// `sm` … `7xl`, `full`, `screen`, …
    #[must_use]
    pub fn filters_form_width(mut self, width: impl Into<String>) -> Self {
        self.filters_form_width = Some(width.into());
        self
    }

    /// A CSS length (`400px`, `50vh`); anything else is ignored.
    #[must_use]
    pub fn filters_form_max_height(mut self, height: impl Into<String>) -> Self {
        let height = height.into();
        let valid = height.trim_end_matches(|character: char| character.is_ascii_alphabetic() || character == '%').parse::<f64>().is_ok()
            && ["px", "rem", "em", "vh", "dvh", "svh", "lvh", "%"].iter().any(|unit| height.ends_with(unit));
        self.filters_form_max_height = valid.then_some(height);
        self
    }

    #[must_use]
    pub fn hidden_filter_indicators(mut self) -> Self {
        self.hidden_filter_indicators = true;
        self
    }

    /// Filters apply when the user presses "Apply".
    #[must_use]
    pub fn defer_filters(mut self) -> Self {
        self.defer_filters = true;
        self
    }

    /// `header` or `footer` (default).
    #[must_use]
    pub fn filters_reset_action_position(mut self, position: impl Into<String>) -> Self {
        let position = position.into();
        self.filters_reset_action_position = (position != "footer").then_some(position);
        self
    }

    // ------------------------------------------------------------ actions

    /// Actions on each row: `Action`s and `ActionGroup`s (`EditAction::make()`, …).
    #[must_use]
    pub fn record_actions(mut self, actions: impl IntoIterator<Item = impl Into<ActionItem>>) -> Self {
        self.record_actions = actions.into_iter().map(Into::into).collect();
        self
    }

    /// `after-columns` (default), `before-columns`, `before-cells`, `after-cells`.
    #[must_use]
    pub fn record_actions_position(mut self, position: impl Into<String>) -> Self {
        self.record_actions_position = position.into();
        self
    }

    /// Actions above the table (a toolbar).
    #[must_use]
    pub fn header_actions(mut self, actions: impl IntoIterator<Item = impl Into<ActionItem>>) -> Self {
        self.header_actions = actions.into_iter().map(Into::into).collect();
        self
    }

    /// Actions over the selected records (`BulkAction`s, `BulkActionGroup`s):
    /// `bulk_actions([DeleteBulkAction::make()])`. A plain `Action` given here runs as a bulk
    /// action (on `call.records`), as in PHP.
    #[must_use]
    pub fn bulk_actions(mut self, actions: impl IntoIterator<Item = impl Into<ActionItem>>) -> Self {
        self.bulk_actions = actions.into_iter().map(|item| item.into().into_bulk()).collect();
        self
    }

    /// Bulk actions under one "Bulk actions" menu.
    #[must_use]
    pub fn grouped_bulk_actions(mut self, actions: impl IntoIterator<Item = impl Into<ActionItem>>) -> Self {
        self.bulk_actions = vec![ActionItem::from(BulkActionGroup::make(actions)).into_bulk()];
        self
    }

    #[must_use]
    pub fn empty_state_actions(mut self, actions: impl IntoIterator<Item = impl Into<ActionItem>>) -> Self {
        self.empty_state_actions = actions.into_iter().map(Into::into).collect();
        self
    }

    /// What the table's actions belong to (the page's resource or relationship).
    #[must_use]
    pub fn with_action_owner(mut self, owner: Option<Arc<ActionOwner>>) -> Self {
        self.action_owner = owner;
        self
    }

    /// The context the table's actions are built in, for a row's record or none.
    pub fn action_context(&self, scope: &Scope, record: Option<&Record>) -> ActionContext {
        ActionContext::new(scope.clone()).with_owner(self.action_owner.clone()).with_record(record.cloned())
    }

    /// Constraints every list of the table has (`modifyQueryUsing`).
    #[must_use]
    pub fn modify_query_using(mut self, constraints: Vec<Constraint>) -> Self {
        self.constraints.extend(constraints);
        self
    }

    // ------------------------------------------------------------ labels

    #[must_use]
    pub fn heading(mut self, heading: impl Into<String>) -> Self {
        self.heading = Some(heading.into());
        self
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    #[must_use]
    pub fn model_label(mut self, label: impl Into<String>) -> Self {
        self.model_label = Some(label.into());
        self
    }

    #[must_use]
    pub fn plural_model_label(mut self, label: impl Into<String>) -> Self {
        self.plural_model_label = Some(label.into());
        self
    }

    // ------------------------------------------------------------ sort and pagination

    /// `default_sort("created_at", "desc")`
    #[must_use]
    pub fn default_sort(mut self, column: impl Into<String>, direction: &str) -> Self {
        self.default_sort = Some((column.into(), direction.eq_ignore_ascii_case("desc")));
        self
    }

    /// Leaves out the primary key that breaks ties between equal sort values.
    #[must_use]
    pub fn default_key_sort(mut self, enabled: bool) -> Self {
        self.default_key_sort = enabled;
        self
    }

    #[must_use]
    pub fn default_sort_option_label(mut self, label: impl Into<String>) -> Self {
        self.default_sort_option_label = Some(label.into());
        self
    }

    /// Paginated with these page sizes (`paginated([10, 25])`).
    #[must_use]
    pub fn paginated(mut self, options: impl IntoIterator<Item = u64>) -> Self {
        self.paginated = true;
        self.page_options = options.into_iter().map(Value::from).collect();
        self
    }

    /// Every record on one page.
    #[must_use]
    pub fn unpaginated(mut self) -> Self {
        self.paginated = false;
        self
    }

    /// Page sizes, `json!("all")` included: `pagination_page_options([json!(10), json!("all")])`.
    #[must_use]
    pub fn pagination_page_options(mut self, options: Vec<Value>) -> Self {
        self.page_options = options;
        self
    }

    #[must_use]
    pub fn default_per_page(mut self, per_page: impl Into<Value>) -> Self {
        self.default_page_option = Some(per_page.into());
        self
    }

    #[must_use]
    pub fn extreme_pagination_links(mut self) -> Self {
        self.extreme_pagination_links = true;
        self
    }

    // ------------------------------------------------------------ search

    #[must_use]
    pub fn search_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.search_placeholder = Some(placeholder.into());
        self
    }

    #[must_use]
    pub fn search_debounce(mut self, milliseconds: u64) -> Self {
        self.search_debounce = milliseconds;
        self
    }

    #[must_use]
    pub fn search_on_blur(mut self) -> Self {
        self.search_on_blur = true;
        self
    }

    /// Shows (or, with `false`, hides) the search box whatever the columns say.
    #[must_use]
    pub fn searchable(mut self, searchable: bool) -> Self {
        self.searchable = Some(searchable);
        self
    }

    /// Also searches these attributes, which are not shown as columns.
    #[must_use]
    pub fn search_attributes(mut self, attributes: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.search_attributes = attributes.into_iter().map(Into::into).collect();
        self
    }

    /// Splits the search into words, each of which must match (default `true`).
    #[must_use]
    pub fn split_search_terms(mut self, split: bool) -> Self {
        self.split_search_terms = split;
        self
    }

    /// Splits the columns' own searches into words.
    #[must_use]
    pub fn split_individual_search_terms(mut self, split: bool) -> Self {
        self.split_individual_search_terms = split;
        self
    }

    // ------------------------------------------------------------ appearance and records

    #[must_use]
    pub fn striped(mut self) -> Self {
        self.striped = true;
        self
    }

    #[must_use]
    pub fn stacked_on_mobile(mut self) -> Self {
        self.stacked_on_mobile = true;
        self
    }

    /// Reloads the records every interval (`10s`).
    #[must_use]
    pub fn poll(mut self, interval: impl Into<String>) -> Self {
        self.polling_interval = Some(interval.into());
        self
    }

    /// The page loads without records; the renderer asks for them right after.
    #[must_use]
    pub fn defer_loading(mut self) -> Self {
        self.defer_loading = true;
        self
    }

    #[must_use]
    pub fn loading_skeleton(mut self) -> Self {
        self.loading_skeleton = true;
        self
    }

    /// Where a row links: `record_url(|record| Some(format!("/posts/{}", record.key_string())))`.
    #[must_use]
    pub fn record_url(mut self, url: impl Fn(&Record) -> Option<String> + Send + Sync + 'static) -> Self {
        self.record_url = Some(Arc::new(url));
        self
    }

    /// Rows don't link anywhere.
    #[must_use]
    pub fn without_record_url(mut self) -> Self {
        self.record_url = Some(Arc::new(|_| None));
        self
    }

    #[must_use]
    pub fn open_record_url_in_new_tab(mut self) -> Self {
        self.open_record_url_in_new_tab = true;
        self
    }

    /// Clicking a row runs this record action.
    #[must_use]
    pub fn record_action(mut self, name: impl Into<String>) -> Self {
        self.record_action = Some(name.into());
        self
    }

    /// Classes per row: `record_classes(|record| …)`.
    #[must_use]
    pub fn record_classes(mut self, classes: impl Fn(&Record) -> Option<String> + Send + Sync + 'static) -> Self {
        self.record_classes = Some(Arc::new(classes));
        self
    }

    /// Shows the selection checkboxes (`true`) or never (`false`); by default when there are
    /// bulk actions.
    #[must_use]
    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = Some(selectable);
        self
    }

    #[must_use]
    pub fn max_selectable_records(mut self, max: u64) -> Self {
        self.max_selectable_records = Some(max);
        self
    }

    #[must_use]
    pub fn select_current_page_only(mut self) -> Self {
        self.select_current_page_only = true;
        self
    }

    /// Which records can be selected.
    #[must_use]
    pub fn check_if_record_is_selectable_using(mut self, check: impl Fn(&Record) -> bool + Send + Sync + 'static) -> Self {
        self.record_selectable = Some(Arc::new(check));
        self
    }

    /// Keeps the selection when the filters or the search change.
    #[must_use]
    pub fn deselect_all_records_when_filtered(mut self, deselect: bool) -> Self {
        self.deselect_all_records_when_filtered = deselect;
        self
    }

    /// Records can be dragged into order, numbered in `column`.
    #[must_use]
    pub fn reorderable(mut self, column: impl Into<String>, direction: &str) -> Self {
        self.reorder = Some(Reorder { column: column.into(), descending: direction.eq_ignore_ascii_case("desc") });
        self
    }

    /// Reorder mode keeps the pages (by default it lists every record).
    #[must_use]
    pub fn paginated_while_reordering(mut self) -> Self {
        self.paginated_while_reordering = true;
        self
    }

    /// Columns can be dragged into another order (kept in the session).
    #[must_use]
    pub fn reorderable_columns(mut self) -> Self {
        self.reorderable_columns = true;
        self
    }

    /// The user's column order (from the session), for `reorderable_columns()` tables.
    #[must_use]
    pub fn with_column_order(mut self, order: Vec<String>) -> Self {
        self.column_order = order;
        self
    }

    /// Whether columns can be reordered by the user.
    pub fn has_reorderable_columns(&self) -> bool {
        self.reorderable_columns
    }

    /// The column order to store: known, shown column names, each once.
    pub fn sanitize_column_order(&self, scope: &Scope, requested: &[Value]) -> Vec<String> {
        let mut order: Vec<String> = Vec::new();

        for name in requested.iter().filter_map(Value::as_str) {
            if self.columns.iter().any(|column| column.name() == name && !column.is_hidden(scope)) && !order.iter().any(|known| known == name) {
                order.push(name.to_owned());
            }
        }

        order
    }

    /// Columns in the user's order: the stored ones first, then the rest as declared.
    fn ordered<'a>(&self, columns: Vec<&'a dyn Column>) -> Vec<&'a dyn Column> {
        if !self.reorderable_columns || self.column_order.is_empty() {
            return columns;
        }

        let mut ordered: Vec<&dyn Column> = self.column_order.iter().filter_map(|name| columns.iter().find(|column| column.name() == name).copied()).collect();

        for column in columns {
            if !ordered.iter().any(|known| known.name() == column.name()) {
                ordered.push(column);
            }
        }

        ordered
    }

    /// Columns of the column manager's list (`json!({"md": 2})` or `2`).
    #[must_use]
    pub fn column_manager_columns(mut self, columns: impl Into<Value>) -> Self {
        let columns = columns.into();
        self.column_manager_columns = Some(if columns.is_object() { columns } else { json!({ "default": columns }) });
        self
    }

    /// `dropdown` (default) or `modal`.
    #[must_use]
    pub fn column_manager_layout(mut self, layout: impl Into<String>) -> Self {
        let layout = layout.into();
        self.column_manager_layout = (layout != "dropdown").then_some(layout);
        self
    }

    #[must_use]
    pub fn empty_state_heading(mut self, heading: impl Into<String>) -> Self {
        self.empty_state_heading = Some(heading.into());
        self
    }

    #[must_use]
    pub fn empty_state_description(mut self, description: impl Into<String>) -> Self {
        self.empty_state_description = Some(description.into());
        self
    }

    #[must_use]
    pub fn empty_state_icon(mut self, icon: impl Into<String>) -> Self {
        self.empty_state_icon = Some(icon.into());
        self
    }

    /// Rendered as a plain list above this many rows; `None` never.
    #[must_use]
    pub fn virtualize(mut self, threshold: Option<u64>) -> Self {
        self.virtualize_threshold = threshold;
        self
    }

    // ------------------------------------------------------------ groups and summaries

    /// Ways to group the rows: `groups(["status".into(), Group::make("author.name").label("Author")])`.
    #[must_use]
    pub fn groups(mut self, groups: Vec<Group>) -> Self {
        self.groups = groups;
        self
    }

    /// The group until the user picks another (`None` direction: ascending).
    #[must_use]
    pub fn default_group(mut self, group: impl Into<Group>, direction: Option<&str>) -> Self {
        let group = group.into();

        if !self.groups.iter().any(|candidate| candidate.column == group.column) {
            self.groups.push(group.clone());
        }

        self.default_group = Some((group.column, direction.map(|direction| direction.eq_ignore_ascii_case("desc"))));
        self
    }

    #[must_use]
    pub fn grouping_settings_hidden(mut self) -> Self {
        self.grouping_settings_hidden = true;
        self
    }

    #[must_use]
    pub fn grouping_direction_setting_hidden(mut self) -> Self {
        self.grouping_direction_setting_hidden = true;
        self
    }

    #[must_use]
    pub fn collapsed_groups_by_default(mut self) -> Self {
        self.collapsed_groups_by_default = true;
        self
    }

    /// Which summaries show: the page's and the whole table's.
    #[must_use]
    pub fn summaries(mut self, page: bool, all_table: bool) -> Self {
        self.page_summary = page;
        self.all_table_summary = all_table;
        self
    }

    // ------------------------------------------------------------ state

    /// Prefixes the table's query-string keys (`posts_search`), for several tables on a page.
    #[must_use]
    pub fn query_string_identifier(mut self, identifier: impl Into<String>) -> Self {
        self.query_string_identifier = Some(identifier.into());
        self
    }

    pub fn identifier(&self) -> Option<&str> {
        self.query_string_identifier.as_deref()
    }

    /// Keeps filters, search, column searches, sort, page size, columns and group in the
    /// session.
    #[must_use]
    pub fn persist_in_session(mut self) -> Self {
        self.persistence.all = true;
        self
    }

    #[must_use]
    pub fn persist_filters_in_session(mut self) -> Self {
        self.persistence.filters = Some(true);
        self
    }

    #[must_use]
    pub fn persist_search_in_session(mut self) -> Self {
        self.persistence.search = Some(true);
        self
    }

    #[must_use]
    pub fn persist_column_searches_in_session(mut self) -> Self {
        self.persistence.column_searches = Some(true);
        self
    }

    #[must_use]
    pub fn persist_sort_in_session(mut self) -> Self {
        self.persistence.sort = Some(true);
        self
    }

    #[must_use]
    pub fn persist_records_per_page_in_session(mut self) -> Self {
        self.persistence.per_page = Some(true);
        self
    }

    #[must_use]
    pub fn persist_columns_in_session(mut self) -> Self {
        self.persistence.columns = Some(true);
        self
    }

    #[must_use]
    pub fn persist_group_in_session(mut self) -> Self {
        self.persistence.group = Some(true);
        self
    }

    /// The state keys kept in the session.
    pub fn persisted_state_keys(&self) -> Vec<&'static str> {
        let persistence = self.persistence;
        let resolve = |setting: Option<bool>| setting.unwrap_or(persistence.all);

        [
            ("filters", resolve(persistence.filters)),
            ("search", resolve(persistence.search)),
            ("columnSearch", resolve(persistence.column_searches)),
            ("sort", resolve(persistence.sort)),
            ("perPage", resolve(persistence.per_page)),
            ("columns", resolve(persistence.columns)),
            ("group", resolve(persistence.group)),
        ]
        .into_iter()
        .filter_map(|(key, on)| on.then_some(key))
        .collect()
    }

    /// Restores the state the request left out from what the session stored, and returns the
    /// state with what to store now (`None`: nothing changed).
    pub fn apply_persisted_state(&self, mut state: TableState, stored: Option<Map<String, Value>>) -> (TableState, Option<Map<String, Value>>) {
        let keys = self.persisted_state_keys();

        if keys.is_empty() {
            return (state, None);
        }

        let mut stored = stored.unwrap_or_default();
        let mut changed = false;

        for key in &keys {
            if state.is_present(key) {
                let value = match *key {
                    "filters" => Value::Object(state.filters.clone()),
                    "search" => state.search.clone().map_or(Value::Null, Value::String),
                    "columnSearch" => Value::Object(state.column_searches.clone()),
                    "sort" => state.sort.clone().map_or(Value::Null, |sort| json!([sort, state.direction])),
                    "perPage" => state.per_page.clone().map_or(Value::Null, Value::String),
                    "columns" => state.toggled_columns.clone().map_or(Value::Null, |columns| json!(columns)),
                    _ => state.group.clone().map_or(Value::Null, |group| json!([group, state.group_direction])),
                };

                stored.insert((*key).to_owned(), value);
                changed = true;
                continue;
            }

            let Some(value) = stored.get(*key) else { continue };
            let pair = |value: &Value| match value {
                Value::Array(items) => items
                    .first()
                    .and_then(Value::as_str)
                    .map(|first| (first.to_owned(), items.get(1).and_then(Value::as_str).filter(|direction| *direction == "asc" || *direction == "desc").map(str::to_owned))),
                _ => None,
            };

            match *key {
                "filters" => {
                    state.filters = value.as_object().cloned().unwrap_or_default();
                    state.filters_restored = true;
                }
                "search" => state.search = value.as_str().filter(|search| !search.is_empty()).map(str::to_owned),
                "columnSearch" => {
                    state.column_searches =
                        value.as_object().map(|searches| searches.iter().filter(|(_, term)| term.is_string()).map(|(name, term)| (name.clone(), term.clone())).collect()).unwrap_or_default()
                }
                "sort" => (state.sort, state.direction) = pair(value).map_or((None, None), |(sort, direction)| (Some(sort), direction)),
                "perPage" => state.per_page = Some(value_text(value)).filter(|size| !size.is_empty()),
                "columns" => state.toggled_columns = value.as_array().map(|columns| columns.iter().filter_map(Value::as_str).map(str::to_owned).collect()),
                _ => {
                    let requested_direction = state.group_direction.clone();
                    (state.group, state.group_direction) = pair(value).map_or((None, None), |(group, direction)| (Some(group), direction));

                    // A new direction for the stored group keeps the group.
                    if state.is_present("groupDirection") && state.group.is_some() {
                        state.group_direction = requested_direction;
                        stored.insert("group".into(), json!([state.group, state.group_direction]));
                        changed = true;
                    }
                }
            }
        }

        (state, changed.then_some(stored))
    }

    // ------------------------------------------------------------ resolution

    /// The model label (`post`, or `record` when nothing names it).
    pub fn model_label_text(&self, scope: &Scope) -> String {
        self.model_label.clone().unwrap_or_else(|| scope.t(strings::RECORD))
    }

    pub fn plural_model_label_text(&self, scope: &Scope) -> String {
        match (&self.plural_model_label, &self.model_label) {
            (Some(plural), _) => plural.clone(),
            (None, Some(model)) => pluralize(model),
            (None, None) => scope.t(strings::RECORDS),
        }
    }

    /// A column by name.
    pub fn column(&self, name: &str) -> Option<&dyn Column> {
        self.columns.iter().find(|column| column.name() == name).map(AsRef::as_ref)
    }

    /// The filters shown for this scope.
    pub fn visible_filters(&self, scope: &Scope) -> Vec<&dyn TableFilter> {
        self.filters.iter().filter(|filter| !filter.is_hidden(scope)).map(AsRef::as_ref).collect()
    }

    /// What the schema options endpoint answers for a searchable select of the filters form
    /// (`component=table.filters`, `path=category.value`): `{options}` matching `search`, or
    /// `{labels}` of chosen `values`. Only the options the filter shows are searched (a
    /// relationship filter's are the related records, loaded as for the page). `None` when
    /// no visible filter has a searchable select at `path`.
    pub(crate) async fn filter_options(&self, scope: &Scope, source: &dyn DataSource, path: &str, search: &str, values: Option<&[Value]>) -> laravel::Result<Option<Value>> {
        fn find<'a>(node: &'a Value, path: &str) -> Option<&'a Map<String, Value>> {
            match node {
                Value::Object(map) if map.get("statePath").and_then(Value::as_str) == Some(path) && map.get("type").and_then(Value::as_str) == Some("Select") => Some(map),
                Value::Object(map) => map.values().find_map(|item| find(item, path)),
                Value::Array(items) => items.iter().find_map(|item| find(item, path)),
                _ => None,
            }
        }

        fn flatten(options: &Value, found: &mut Vec<(String, String)>) {
            for option in options.as_array().into_iter().flatten() {
                match option.get("options") {
                    Some(group) => flatten(group, found),
                    None => found.push((option.get("value").map(value_text).unwrap_or_default(), option.get("label").map(value_text).unwrap_or_default())),
                }
            }
        }

        let name = path.split('.').next().unwrap_or_default();
        let Some(filter) = self.visible_filters(scope).into_iter().find(|filter| filter.name() == name) else { return Ok(None) };
        let context = self.context(scope, source).await?;
        let form = Value::Array(filter.form(scope, &context));
        let Some(field) = find(&form, path).filter(|field| field.get("searchable") == Some(&Value::Bool(true))) else { return Ok(None) };
        let mut options = Vec::new();
        flatten(field.get("options").unwrap_or(&Value::Null), &mut options);

        if let Some(values) = values {
            let labels: Map<String, Value> = values
                .iter()
                .filter_map(|value| {
                    let key = value_text(value);
                    options.iter().find(|(option, _)| *option == key).map(|(_, label)| (key, json!(label)))
                })
                .collect();

            return Ok(Some(json!({ "labels": labels })));
        }

        let search = search.to_lowercase();
        let matching: Vec<Value> =
            options.into_iter().filter(|(_, label)| label.to_lowercase().contains(&search)).take(FILTER_OPTIONS_LIMIT).map(|(value, label)| json!({ "value": value, "label": label })).collect();

        Ok(Some(json!({ "options": matching })))
    }

    /// The columns shown, honouring the column manager.
    pub fn visible_columns(&self, scope: &Scope, state: &TableState) -> Vec<&dyn Column> {
        self.columns
            .iter()
            .filter(|column| !column.is_hidden(scope))
            .filter(|column| {
                let base = column.base();

                if !base.toggleable {
                    return true;
                }

                match &state.toggled_columns {
                    Some(toggled) => toggled.contains(&base.name),
                    None => !base.toggled_hidden_by_default,
                }
            })
            .map(AsRef::as_ref)
            .collect()
    }

    fn has_toggleable_columns(&self) -> bool {
        self.columns.iter().any(|column| column.base().toggleable)
    }

    /// Whether the search box shows.
    pub fn is_searchable(&self, scope: &Scope) -> bool {
        match self.searchable {
            Some(searchable) => searchable,
            None => !self.search_attributes.is_empty() || self.columns.iter().any(|column| !column.is_hidden(scope) && column.is_globally_searchable()),
        }
    }

    /// Whether the selection checkboxes show: by default when a bulk action is visible.
    pub fn is_selection_enabled(&self, scope: &Scope) -> bool {
        self.selectable.unwrap_or_else(|| {
            let context = self.action_context(scope, None);
            self.bulk_actions.iter().any(|item| item.is_visible(&context))
        })
    }

    /// The most records a bulk action may receive.
    pub fn max_selectable(&self) -> Option<u64> {
        self.max_selectable_records
    }

    pub fn is_record_selectable(&self, record: &Record) -> bool {
        if self.selectable == Some(false) {
            return false;
        }

        self.record_selectable.as_ref().is_none_or(|check| check(record))
    }

    fn is_reorderable(&self) -> bool {
        self.reorder.is_some()
    }

    fn is_unpaginated_for_reordering(&self, state: &TableState) -> bool {
        self.is_reorderable() && state.reordering && !self.paginated_while_reordering
    }

    /// The filters' state: the request's, or each filter's default until the filters are
    /// given (or restored from the session).
    pub fn effective_filter_state(&self, scope: &Scope, state: &TableState) -> Map<String, Value> {
        let mut filters = state.filters.clone();
        let given = state.filters_restored || state.is_present("filters");

        for filter in self.visible_filters(scope) {
            if !filters.contains_key(filter.name())
                && !given
                && let Some(default) = &filter.base().default
            {
                filters.insert(filter.name().to_owned(), Value::Object(default.clone()));
            }
        }

        filters
    }

    fn filter_state(&self, filter: &dyn TableFilter, filters: &Map<String, Value>) -> FilterState {
        filter.complete_state(filters.get(filter.name()).and_then(Value::as_object).cloned().unwrap_or_default())
    }

    /// The group the rows are grouped by, with its direction (`true`: descending).
    fn grouping(&self, state: &TableState) -> Option<(&Group, bool)> {
        let default = self.default_group.as_ref().and_then(|(column, direction)| self.groups.iter().find(|group| group.column == *column).map(|group| (group, *direction)));
        let group = match &state.group {
            Some(requested) if !self.grouping_settings_hidden => {
                if requested.is_empty() {
                    None
                } else {
                    self.groups.iter().find(|group| group.column == *requested).or(default.map(|(group, _)| group))
                }
            }
            _ => default.map(|(group, _)| group),
        }?;

        let default_direction = match default {
            Some((default, Some(descending))) if default.column == group.column => descending,
            _ => false,
        };
        let descending = if self.grouping_direction_setting_hidden { default_direction } else { state.group_direction.as_deref().map_or(default_direction, |direction| direction == "desc") };

        Some((group, descending))
    }

    /// The sort the query uses: the requested column when it is shown and sortable, else the
    /// default sort (none while ordered by the reorder column). `(column, descending,
    /// requested)`.
    fn effective_sort(&self, scope: &Scope, state: &TableState) -> Option<(String, bool, bool)> {
        if let Some(requested) = &state.sort
            && self.columns.iter().any(|column| column.name() == requested && !column.is_hidden(scope) && column.is_sortable())
        {
            return Some((requested.clone(), state.descending(), true));
        }

        if self.is_reorderable() {
            return None;
        }

        self.default_sort.as_ref().map(|(column, descending)| (column.clone(), *descending, false))
    }

    /// The page size: the requested one when offered, the default, `10`, or the first option.
    fn per_page(&self, state: &TableState) -> Value {
        if let Some(requested) = &state.per_page {
            let requested = requested.parse::<u64>().map_or_else(|_| Value::String(requested.clone()), Value::from);

            if self.page_options.contains(&requested) {
                return requested;
            }
        }

        if let Some(default) = &self.default_page_option {
            return default.clone();
        }

        if self.page_options.is_empty() || self.page_options.contains(&json!(10)) { json!(10) } else { self.page_options[0].clone() }
    }

    /// The list query of a state: constraints from the table, filters, search and column
    /// searches; the order; the relationships to load. Page and page size are left to
    /// [`render`](Self::render).
    pub fn query(&self, scope: &Scope, state: &TableState) -> ListQuery {
        let mut query = ListQuery { constraints: self.constraints.clone(), page: state.page.max(1), no_key_tiebreak: !self.default_key_sort, ..ListQuery::default() };
        let filters = self.effective_filter_state(scope, state);

        for filter in self.visible_filters(scope) {
            let filter_state = self.filter_state(filter, &filters);

            filter.apply(&filter_state, &mut query);

            if !filter.is_active(&filter_state) {
                filter.apply_inactive(&mut query);
            }
        }

        if let Some(search) = state.search.as_deref().map(str::trim).filter(|search| !search.is_empty())
            && self.searchable != Some(false)
        {
            let mut columns: Vec<String> = self.columns.iter().filter(|column| !column.is_hidden(scope) && column.is_globally_searchable()).flat_map(|column| column.base().search_columns()).collect();
            columns.extend(self.search_attributes.iter().cloned());

            if !columns.is_empty() {
                for term in split(search, self.split_search_terms) {
                    query.constraints.push(Constraint::Search(columns.clone(), term));
                }
            }
        }

        for (name, term) in &state.column_searches {
            let Some(column) = self.columns.iter().find(|column| column.name() == name && !column.is_hidden(scope) && column.is_individually_searchable()) else { continue };
            let split_terms = column.base().split_individual_search.unwrap_or(self.split_individual_search_terms);

            for part in split(&value_text(term), split_terms) {
                query.constraints.push(Constraint::Search(column.base().search_columns(), part));
            }
        }

        if let Some((group, descending)) = self.grouping(state) {
            query.group_order = Some((group.column.clone(), descending));
        }

        match self.effective_sort(scope, state) {
            Some((name, descending, _)) => {
                let columns = self.column(&name).map_or_else(|| vec![name.clone()], |column| column.base().sort_columns());
                let mut columns = columns.into_iter();
                query.sort = columns.next().map(|column| (column, descending));
                query.then_by = columns.map(|column| (column, descending)).collect();
            }
            None => {
                if let Some(reorder) = &self.reorder {
                    query.sort = Some((reorder.column.clone(), reorder.descending));
                }
            }
        }

        let mut with: Vec<String> = Vec::new();
        for relation in
            self.columns.iter().flat_map(|column| column.relationships()).chain(self.groups.iter().filter_map(|group| group.column.rsplit_once('.').map(|(relation, _)| relation.to_owned())))
        {
            if !with.contains(&relation) {
                with.push(relation);
            }
        }
        query.with = with;

        query
    }

    /// Loads the options of the relationships columns and filters show.
    pub async fn context(&self, scope: &Scope, source: &dyn DataSource) -> laravel::Result<ColumnContext> {
        let mut context = ColumnContext { translator: scope.translator.clone(), ..ColumnContext::default() };
        let relations: HashSet<String> =
            self.columns.iter().flat_map(|column| column.relations_to_preload()).chain(self.visible_filters(scope).into_iter().flat_map(|filter| filter.relations_to_preload())).collect();

        for relation in relations {
            let options = source.options(&relation, None, 0).await?;
            context.relation_options.insert(relation, options);
        }

        Ok(context)
    }

    /// The selection fingerprint: a change of filters, search, column searches or tab
    /// clears the selection.
    fn selection_scope(&self, state: &TableState, grouping: Option<(&Group, bool)>, select_groups_only: bool) -> Option<String> {
        let grouping = select_groups_only.then(|| json!([grouping.map(|(group, _)| group.column.clone()), grouping.map_or("asc", |(_, descending)| if descending { "desc" } else { "asc" })]));
        let short = |text: String| md5_hex(&text)[..12].to_owned();
        let fingerprint = || {
            short(php_json(&json!([
                Value::Object(state.filters.clone()),
                state.search.clone().map_or(Value::Null, Value::String),
                Value::Object(state.column_searches.clone()),
                state.active_tab.clone().map_or(Value::Null, Value::String),
            ])))
        };

        if !self.deselect_all_records_when_filtered {
            return grouping.map(|grouping| short(php_json(&grouping)));
        }

        match grouping {
            Some(grouping) => Some(short(php_json(&json!([grouping, fingerprint()])))),
            None => Some(fingerprint()),
        }
    }

    /// Records of a page or the selection, read again with the table's constraints so a
    /// request can only reach records the table lists.
    pub async fn records_by_keys(&self, scope: &Scope, source: &dyn DataSource, keys: Vec<Value>) -> laravel::Result<Vec<Record>> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }

        let query =
            ListQuery { constraints: [self.constraints.clone(), vec![Constraint::Keys(keys)]].concat(), with_trashed: crate::source::Trashed::With, page: 1, per_page: 0, ..ListQuery::default() };
        let _ = scope;

        Ok(source.list(query).await?.records)
    }

    /// Every record matching the state's filters and search (a bulk action's "select all").
    pub async fn all_filtered_records(&self, scope: &Scope, state: &TableState, source: &dyn DataSource) -> laravel::Result<Vec<Record>> {
        let mut query = self.query(scope, state);
        query.page = 1;
        query.per_page = 0;
        query.with = Vec::new();

        Ok(source.list(query).await?.records)
    }

    // ------------------------------------------------------------ rendering

    /// Reads the page of records for a state and returns the table (`TableSchema`).
    pub async fn render(&self, scope: &Scope, state: &TableState, source: &dyn DataSource) -> laravel::Result<Value> {
        let context = self.context(scope, source).await?;
        let defer = self.defer_loading && !state.load_deferred;
        let grouping = self.grouping(state);
        let visible_columns = self.visible_columns(scope, state);
        let filters = self.visible_filters(scope);
        let filter_state = self.effective_filter_state(scope, state);
        let mut query = self.query(scope, state);
        let per_page = self.per_page(state);
        let unpaginated = !self.paginated || per_page == json!("all") || self.is_unpaginated_for_reordering(state);
        // The Reorder button only for users the reorder endpoint lets through (`can(Update)`).
        let reorderable = self.is_reorderable() && self.allows_update(scope).await;

        query.per_page = if unpaginated { 0 } else { per_page.as_u64().unwrap_or(10).max(1) };

        let page = if defer {
            Paginated { records: Vec::new(), total: 0 }
        } else {
            let mut page = source.list(query.clone()).await?;

            // A page past the end shows the last page.
            if !unpaginated && page.records.is_empty() && page.total > 0 {
                let last = page.total.div_ceil(query.per_page);

                if query.page > last {
                    query.page = last;
                    page = source.list(query.clone()).await?;
                }
            }

            page
        };

        let records: Vec<Value> = if defer {
            Vec::new()
        } else {
            let count = page.records.len();

            let owners = self.record_owners(scope, &page.records).await;

            page.records
                .iter()
                .zip(owners)
                .enumerate()
                .map(|(index, (record, owner))| self.record(scope, record, RowLoop { index, count }, &visible_columns, grouping.map(|(group, _)| group), &context, owner))
                .collect()
        };

        let plural = self.plural_model_label_text(scope);
        let sort = self.effective_sort(scope, state);
        let mut indicators = Vec::new();

        for filter in &filters {
            for indicator in filter.indicators(&self.filter_state(*filter, &filter_state), &context) {
                let mut object = Map::new();
                object.insert("filter".into(), json!(filter.name()));
                object.insert("label".into(), json!(indicator.label));
                put(&mut object, "removeField", indicator.remove_field.clone());
                put(&mut object, "removable", (!indicator.removable).then_some(false));
                indicators.push(Value::Object(object));
            }
        }

        let mut explicit_keys: Vec<&str> = self.persisted_state_keys();
        if !explicit_keys.contains(&"filters") && filters.iter().any(|filter| filter.base().default.is_some()) {
            explicit_keys.push("filters");
        }

        let table_context = self.action_context(scope, None);
        let header_actions: Vec<Value> = schemas(&self.header_actions, &table_context);
        let bulk_actions: Vec<Value> = schemas(&self.bulk_actions, &table_context);
        let empty_actions: Vec<Value> = schemas(&self.empty_state_actions, &table_context);
        let selection = self.is_selection_enabled(scope);
        let select_groups_only = false;
        let column_manager = self.has_toggleable_columns() || self.reorderable_columns;

        let mut table = Map::new();
        let mut set = |key: &str, value: Value| put(&mut table, key, value);

        set("type", json!("Table"));
        set("identifier", json!(self.query_string_identifier));
        set("heading", json!(self.heading));
        set("description", json!(self.description));
        set("modelLabel", json!(self.model_label_text(scope)));
        set("pluralModelLabel", json!(plural));
        let shown: Vec<&dyn Column> = self.columns.iter().filter(|column| !column.is_hidden(scope)).map(AsRef::as_ref).collect();
        set("columns", Value::Array(self.ordered(shown).iter().map(|column| column.schema(scope, &context)).collect()));
        set("visibleColumns", json!(self.ordered(visible_columns.clone()).iter().map(|column| column.name()).collect::<Vec<_>>()));
        set("reorderableColumns", json!(self.reorderable_columns.then_some(true)));
        set("toggleableColumns", json!(self.has_toggleable_columns().then_some(true)));
        set("filters", if filters.is_empty() { Value::Null } else { Value::Array(filters.iter().map(|filter| filter.schema(scope, &context)).collect()) });
        set("filtersLayout", json!(self.filters_layout));
        set("deferFilters", json!(self.defer_filters.then_some(true)));
        set("persistedState", if explicit_keys.is_empty() { Value::Null } else { json!(explicit_keys) });
        set("filtersFormColumns", json!(self.filters_form_columns));
        set("filtersFormWidth", json!(self.filters_form_width));
        set("filtersFormMaxHeight", json!(self.filters_form_max_height));
        set("hiddenFilterIndicators", json!(self.hidden_filter_indicators.then_some(true)));
        set("filterState", if filter_state.is_empty() { Value::Null } else { php_lists(Value::Object(filter_state.clone())) });
        set("filterIndicators", if indicators.is_empty() { Value::Null } else { Value::Array(indicators) });
        set("headerActions", if header_actions.is_empty() { Value::Null } else { Value::Array(header_actions) });
        set("bulkActions", if bulk_actions.is_empty() { Value::Null } else { Value::Array(bulk_actions) });
        set("recordActionsPosition", json!(self.record_actions_position));
        set("recordAction", json!(self.record_action));
        set("records", if defer { Value::Null } else { Value::Array(records) });
        set("pagination", if defer { Value::Null } else { self.pagination(state, &query, &page, unpaginated, &per_page) });
        set("sort", sort.as_ref().map_or(Value::Null, |(column, descending, _)| json!({ "column": column, "direction": if *descending { "desc" } else { "asc" } })));
        set("defaultSortOptionLabel", json!(self.default_sort_option_label));
        set("deferColumnManager", Value::Null);
        set("columnManagerLayout", json!(self.column_manager_layout.clone().filter(|_| column_manager)));
        set("columnManagerColumns", json!(self.column_manager_columns.clone().filter(|_| column_manager)));
        set("filtersResetActionPosition", json!(self.filters_reset_action_position));
        set("extremePaginationLinks", json!(self.extreme_pagination_links.then_some(true)));
        set("loadingSkeleton", json!(self.loading_skeleton.then_some(true)));
        set("search", json!(state.search));
        set("columnSearches", if state.column_searches.is_empty() { Value::Null } else { Value::Object(state.column_searches.clone()) });
        set("searchable", json!(self.is_searchable(scope).then_some(true)));
        set("stackedOnMobile", json!(self.stacked_on_mobile.then_some(true)));
        set("searchPlaceholder", json!(self.search_placeholder.clone().unwrap_or_else(|| scope.t(strings::SEARCH_PLACEHOLDER))));
        set("searchDebounce", json!(self.search_debounce));
        set("searchOnBlur", json!(self.search_on_blur.then_some(true)));
        set("striped", json!(self.striped.then_some(true)));
        set("selectable", json!(selection.then_some(true)));
        set("selectCurrentPageOnly", json!(self.select_current_page_only.then_some(true)));
        set("maxSelectableRecords", json!(self.max_selectable_records.filter(|_| selection)));
        set("selectionScope", if selection { json!(self.selection_scope(state, grouping, select_groups_only)) } else { Value::Null });
        set("pollingInterval", json!(self.polling_interval));
        set("reorderable", json!(reorderable.then_some(true)));

        if reorderable {
            set("reordering", json!(state.reordering.then_some(true)));
            set("paginatedWhileReordering", json!(self.paginated_while_reordering.then_some(true)));
        }

        set("deferLoading", json!(defer.then_some(true)));
        set(
            "emptyState",
            json!({
                "heading": self.empty_state_heading.clone().unwrap_or_else(|| scope.t_with(strings::EMPTY_HEADING, &[("label", &plural)])),
                "description": self.empty_state_description,
                "icon": self.empty_state_icon.clone().unwrap_or_else(|| "inbox".into()),
                "actions": if empty_actions.is_empty() { Value::Null } else { Value::Array(empty_actions) },
            }),
        );

        if !defer {
            set("summaries", self.compute_summaries(scope, state, source, &query, &page, &visible_columns, unpaginated).await?);
        }

        set("virtualize", self.virtualize_threshold.map_or(Value::Null, |threshold| json!({ "threshold": threshold })));

        if !self.groups.is_empty() {
            set("groups", if self.grouping_settings_hidden { Value::Null } else { Value::Array(self.groups.iter().map(|group| json!({ "id": group.column, "label": group.label_text() })).collect()) });
            set("groupingDirectionSettingHidden", json!(self.grouping_direction_setting_hidden.then_some(true)));

            if let Some((group, descending)) = grouping {
                let mut grouping = Map::new();
                grouping.insert("group".into(), json!(group.column));
                grouping.insert("label".into(), json!(group.label_text()));
                grouping.insert("direction".into(), json!(if descending { "desc" } else { "asc" }));
                put(&mut grouping, "collapsible", group.collapsible.then_some(true));
                put(&mut grouping, "collapsedByDefault", self.collapsed_groups_by_default.then_some(true));
                set("grouping", Value::Object(grouping));

                if !defer {
                    set("recordGroups", self.record_groups(scope, state, source, &query, &page, group, &visible_columns).await?);
                }
            }
        }

        Ok(Value::Object(table))
    }

    /// The record abilities (`can(Update)`…) the table's record actions are authorised by.
    pub(crate) fn record_abilities(&self) -> Vec<crate::resource::Ability> {
        let mut abilities = Vec::new();

        for ability in self.record_actions.iter().flat_map(ActionItem::resolvable_actions).filter_map(|action| action.ability) {
            if !abilities.contains(&ability) {
                abilities.push(ability);
            }
        }

        abilities
    }

    /// Whether the user may update the table's records (no record in the scope): what the
    /// reorder endpoint checks. `true` without an owner that answers abilities.
    async fn allows_update(&self, scope: &Scope) -> bool {
        let Some(owner) = &self.action_owner else { return true };

        if let Some((_, allowed)) = owner.abilities.iter().find(|(ability, _)| *ability == crate::resource::Ability::Update) {
            return *allowed;
        }

        match &owner.can {
            Some(can) => can(crate::resource::Ability::Update, scope.clone()).await,
            None => true,
        }
    }

    /// Each row's action owner with the record's own abilities (`can(Update)` for that record),
    /// as PHP authorises a record action against its record; `None` keeps the table's owner.
    /// `Update` is asked too when an inline-editable column is shown, to disable its cells.
    async fn record_owners(&self, scope: &Scope, records: &[Record]) -> Vec<Option<Arc<ActionOwner>>> {
        let mut abilities = self.record_abilities();

        if !abilities.contains(&crate::resource::Ability::Update) && self.columns.iter().any(|column| column.editable().is_some() && !column.is_hidden(scope)) {
            abilities.push(crate::resource::Ability::Update);
        }

        let Some(owner) = self.action_owner.as_ref().filter(|owner| owner.can.is_some() && !abilities.is_empty()) else {
            return vec![None; records.len()];
        };
        let mut owners = Vec::with_capacity(records.len());

        for record in records {
            owners.push(Some(owner.for_record(scope, record, &abilities).await));
        }

        owners
    }

    /// One row: key, link, selectability, classes, group, cells and record actions.
    #[allow(clippy::too_many_arguments)]
    fn record(&self, scope: &Scope, record: &Record, row: RowLoop, columns: &[&dyn Column], group: Option<&Group>, context: &ColumnContext, owner: Option<Arc<ActionOwner>>) -> Value {
        let mut cells = Map::new();

        // As PHP's `isDisabledForRecord()`: a user refused `update` on the record gets its
        // inline-editable cells disabled (the cell endpoint refuses the edit anyway).
        let may_update = owner.as_ref().is_none_or(|owner| owner.allows(crate::resource::Ability::Update));

        for column in columns {
            let mut cell = column.cell(record, scope, row, context);

            if !may_update
                && column.editable().is_some()
                && let Value::Object(object) = &mut cell
            {
                object.insert("disabled".into(), Value::Bool(true));
            }

            cells.insert(column.name().to_owned(), cell);
        }

        let action_context = match owner {
            Some(owner) => ActionContext::new(scope.clone()).with_owner(Some(owner)).with_record(Some(record.clone())),
            None => self.action_context(scope, Some(record)),
        };
        let actions: Vec<Value> = schemas(&self.record_actions, &action_context);
        let url = self.record_url.as_ref().and_then(|url| url(record)).and_then(|url| safe_url(&url));
        let mut object = Map::new();

        object.insert("key".into(), record.key.clone());
        put(&mut object, "openUrlInNewTab", (url.is_some() && self.open_record_url_in_new_tab).then_some(true));
        put(&mut object, "url", url);
        put(&mut object, "selectable", self.is_record_selectable(record).then_some(true));
        put(&mut object, "classes", self.record_classes.as_ref().and_then(|classes| classes(record)));
        put(&mut object, "group", group.map(|group| group.key_of(record)));
        object.insert("cells".into(), Value::Object(cells));
        put(&mut object, "actions", (!actions.is_empty()).then_some(Value::Array(actions)));

        Value::Object(object)
    }

    fn pagination(&self, state: &TableState, query: &ListQuery, page: &Paginated, unpaginated: bool, per_page: &Value) -> Value {
        let count = page.records.len() as u64;

        if unpaginated {
            if !self.paginated || self.is_unpaginated_for_reordering(state) {
                return Value::Null;
            }

            return json!({ "currentPage": 1, "lastPage": 1, "perPage": "all", "total": count, "from": if count > 0 { 1 } else { 0 }, "to": count, "pageOptions": self.page_options });
        }

        let size = query.per_page.max(1);
        let last = page.total.div_ceil(size).max(1);
        let current = query.page.clamp(1, last);
        let from = if count == 0 { 0 } else { (current - 1) * size + 1 };
        let to = if count == 0 { 0 } else { from + count - 1 };
        let _ = per_page;

        json!({ "currentPage": current, "lastPage": last, "perPage": size, "total": page.total, "from": from, "to": to, "pageOptions": self.page_options })
    }

    /// The columns' summaries: `{page?, all?}`.
    #[allow(clippy::too_many_arguments)]
    async fn compute_summaries(
        &self,
        scope: &Scope,
        state: &TableState,
        source: &dyn DataSource,
        query: &ListQuery,
        page: &Paginated,
        columns: &[&dyn Column],
        unpaginated: bool,
    ) -> laravel::Result<Value> {
        let summarized: Vec<&&dyn Column> = columns.iter().filter(|column| !column.base().summarizers.is_empty()).collect();

        if summarized.is_empty() || (!self.page_summary && !self.all_table_summary) {
            return Ok(Value::Null);
        }

        let _ = (scope, state);
        let plural = self.plural_model_label_text(scope);
        let mut summaries = Map::new();

        if self.page_summary && !unpaginated && !page.records.is_empty() && page.total > page.records.len() as u64 {
            let mut page_query = query.clone();
            page_query.constraints.push(Constraint::Keys(page.records.iter().map(|record| record.key.clone()).collect()));

            summaries.insert(
                "page".into(),
                json!({ "label": scope.t(summarizers::strings::PAGE), "values": summarize(scope, source, &page_query, &summarized, None).await?.remove("").unwrap_or_default() }),
            );
        }

        if self.all_table_summary {
            summaries.insert(
                "all".into(),
                json!({ "label": scope.t_with(summarizers::strings::ALL, &[("label", &plural)]), "values": summarize(scope, source, query, &summarized, None).await?.remove("").unwrap_or_default() }),
            );
        }

        Ok(if summaries.is_empty() { Value::Null } else { Value::Object(summaries) })
    }

    #[allow(clippy::too_many_arguments)]
    async fn record_groups(&self, scope: &Scope, state: &TableState, source: &dyn DataSource, query: &ListQuery, page: &Paginated, group: &Group, columns: &[&dyn Column]) -> laravel::Result<Value> {
        let _ = state;
        let mut keys: Vec<String> = Vec::new();

        for record in &page.records {
            let key = group.key_of(record);

            if !keys.contains(&key) {
                keys.push(key);
            }
        }

        let summarized: Vec<&&dyn Column> = columns.iter().filter(|column| !column.base().summarizers.is_empty()).collect();
        let mut group_summaries = if summarized.is_empty() || group.column.contains('.') { HashMap::new() } else { summarize(scope, source, query, &summarized, Some(group.column.clone())).await? };
        let label = group.label_text();

        Ok(Value::Array(
            keys.into_iter()
                .map(|key| {
                    let mut object = Map::new();
                    object.insert("key".into(), json!(key));
                    object.insert("title".into(), json!(format!("{label}: {}", if key.is_empty() { scope.t(strings::GROUP_EMPTY) } else { key.clone() })));
                    put(&mut object, "summary", group_summaries.remove(&key).filter(|summary| !summary.is_empty()).map(Value::Object));
                    put(&mut object, "collapsible", group.collapsible.then_some(true));
                    Value::Object(object)
                })
                .collect(),
        ))
    }

    /// Reorders the records whose keys the renderer sends, among the records the table lists:
    /// the moved records swap the positions they hold, or, with missing or tied positions,
    /// every listed record is renumbered.
    pub async fn reorder_records(&self, source: &dyn DataSource, order: Vec<Value>) -> laravel::Result<()> {
        let Some(reorder) = &self.reorder else { return Err(laravel::abort(403)) };
        let keys: Vec<String> = order.iter().filter(|key| matches!(key, Value::String(_) | Value::Number(_))).map(value_text).fold(Vec::new(), |mut keys, key| {
            if !keys.contains(&key) {
                keys.push(key);
            }
            keys
        });

        let listed_query = ListQuery { constraints: self.constraints.clone(), sort: Some((reorder.column.clone(), reorder.descending)), page: 1, per_page: 0, ..ListQuery::default() };
        let listed = source.list(listed_query).await?.records;
        let moved: Vec<&Record> = keys.iter().filter_map(|key| listed.iter().find(|record| record.key_string() == *key)).collect();

        if moved.len() != keys.len() {
            return Err(laravel::abort(404));
        }

        let mut positions: Vec<Value> = moved.iter().map(|record| record.attributes.get(&reorder.column).cloned().unwrap_or(Value::Null)).collect();
        let distinct: HashSet<String> = positions.iter().map(value_text).collect();

        if !positions.iter().any(Value::is_null) && distinct.len() == positions.len() {
            positions.sort_by(|a, b| a.as_f64().unwrap_or_default().partial_cmp(&b.as_f64().unwrap_or_default()).unwrap_or(std::cmp::Ordering::Equal));

            if reorder.descending {
                positions.reverse();
            }

            for (record, position) in moved.iter().zip(positions) {
                if value_text(record.attributes.get(&reorder.column).unwrap_or(&Value::Null)) != value_text(&position) {
                    source.update(record.key.clone(), Map::from_iter([(reorder.column.clone(), position)])).await?;
                }
            }

            return Ok(());
        }

        let mut queue = keys.clone().into_iter();
        let sequence: Vec<String> = listed.iter().map(|record| record.key_string()).map(|key| if keys.contains(&key) { queue.next().unwrap_or(key) } else { key }).collect();
        let count = sequence.len();

        for (index, key) in sequence.iter().enumerate() {
            let position = if reorder.descending { count - index } else { index + 1 };
            let Some(record) = listed.iter().find(|record| record.key_string() == *key) else { continue };

            if value_text(record.attributes.get(&reorder.column).unwrap_or(&Value::Null)) != position.to_string() {
                source.update(record.key.clone(), Map::from_iter([(reorder.column.clone(), json!(position))])).await?;
            }
        }

        Ok(())
    }
}

/// The aggregates of the summarized columns, per group key (`""` without grouping):
/// `{column: [{label, value}]}`.
async fn summarize(scope: &Scope, source: &dyn DataSource, query: &ListQuery, columns: &[&&dyn Column], group_by: Option<String>) -> laravel::Result<HashMap<String, Map<String, Value>>> {
    let mut groups: HashMap<String, Map<String, Value>> = HashMap::new();
    let mut base = query.clone();
    base.sort = None;
    base.then_by = Vec::new();
    base.group_order = None;

    for column in columns {
        let base_column = column.base();

        for summarizer in &base_column.summarizers {
            let attribute = summarizer.attribute.clone().unwrap_or_else(|| base_column.name.clone());

            if attribute.contains('.') {
                continue;
            }

            let mut per_group: HashMap<String, Vec<Value>> = HashMap::new();

            for function in summarizer.aggregates() {
                for (group, value) in source.aggregate(base.clone(), function, attribute.clone(), group_by.clone()).await? {
                    per_group.entry(if group_by.is_some() { value_text(&group) } else { String::new() }).or_default().push(value);
                }
            }

            if group_by.is_none() && per_group.is_empty() {
                per_group.insert(String::new(), summarizer.aggregates().iter().map(|function| if *function == Aggregate::Count { json!(0) } else { Value::Null }).collect());
            }

            for (group, values) in per_group {
                if let Some(entries) = groups.entry(group).or_default().entry(base_column.name.clone()).or_insert_with(|| json!([])).as_array_mut() {
                    entries.push(summarizer.entry(&values, scope))
                }
            }
        }
    }

    Ok(groups)
}

/// The search split into words, or the trimmed phrase.
fn split(search: &str, words: bool) -> Vec<String> {
    if words { search.split_whitespace().map(str::to_owned).collect() } else { Some(search.trim().to_owned()).filter(|search| !search.is_empty()).into_iter().collect() }
}

/// `filters![SelectFilter::make("status"), …]`
#[macro_export]
macro_rules! filters {
    ($($filter:expr),* $(,)?) => {
        vec![$(Box::new($filter) as Box<dyn $crate::tables::TableFilter>),*]
    };
}

#[cfg(test)]
mod tests {
    use super::Table;
    use crate::actions::{Action, ActionGroup, ActionItem, BulkActionGroup, find};

    /// What the action endpoint resolves for a bulk request (`"bulk": 1`): the first action
    /// must be a bulk action.
    fn resolves_as_bulk(items: &[ActionItem], name: &str) -> bool {
        find(items, name).and_then(|chain| chain.first().map(Action::is_bulk)).unwrap_or(false)
    }

    #[test]
    fn plain_actions_given_as_bulk_actions_run_as_bulk_actions() {
        let table = Table::new().bulk_actions([
            ActionItem::from(Action::make("feature")),
            ActionGroup::make([Action::make("archive"), Action::make("publish")]).into(),
            BulkActionGroup::make([Action::make("tag")]).into(),
        ]);

        for name in ["feature", "archive", "publish", "tag"] {
            assert!(resolves_as_bulk(&table.bulk_actions, name), "{name}");
        }

        let grouped = Table::new().grouped_bulk_actions([Action::make("feature")]);
        assert!(resolves_as_bulk(&grouped.bulk_actions, "feature"));

        // Header and record actions stay as they are.
        let table = Table::new().header_actions([Action::make("feature")]);
        assert!(!resolves_as_bulk(&table.header_actions, "feature"));
    }
}
