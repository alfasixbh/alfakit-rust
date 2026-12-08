//! Tables: columns over a data source's records, with search, sort, pagination and actions.

mod columns;
mod state;

pub use columns::{Column, TextColumn};
pub use state::TableState;

use serde_json::{Map, Value, json};

use crate::actions::Action;
use crate::record::Record;
use crate::scope::Scope;
use crate::source::{Constraint, ListQuery, Paginated};

/// A table: what a list page shows.
pub struct Table {
    pub(crate) columns: Vec<Box<dyn Column>>,
    pub(crate) record_actions: Vec<Action>,
    pub(crate) header_actions: Vec<Action>,
    pub(crate) default_sort: Option<(String, bool)>,
    pub(crate) per_page: u64,
    pub(crate) page_options: Vec<u64>,
    pub(crate) search_placeholder: Option<String>,
    pub(crate) empty_heading: Option<String>,
    pub(crate) record_url: bool,
}

impl Default for Table {
    fn default() -> Self {
        Self {
            columns: Vec::new(),
            record_actions: Vec::new(),
            header_actions: Vec::new(),
            default_sort: None,
            per_page: 10,
            page_options: vec![10, 25, 50],
            search_placeholder: None,
            empty_heading: None,
            record_url: true,
        }
    }
}

impl Table {
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn columns(mut self, columns: Vec<Box<dyn Column>>) -> Self {
        self.columns = columns;
        self
    }

    #[must_use]
    pub fn record_actions(mut self, actions: Vec<Action>) -> Self {
        self.record_actions = actions;
        self
    }

    #[must_use]
    pub fn header_actions(mut self, actions: Vec<Action>) -> Self {
        self.header_actions = actions;
        self
    }

    /// `default_sort("created_at", "desc")`
    #[must_use]
    pub fn default_sort(mut self, column: impl Into<String>, direction: &str) -> Self {
        self.default_sort = Some((column.into(), direction == "desc"));
        self
    }

    #[must_use]
    pub fn paginated(mut self, options: impl IntoIterator<Item = u64>) -> Self {
        self.page_options = options.into_iter().collect();
        self.per_page = self.page_options.first().copied().unwrap_or(10);
        self
    }

    #[must_use]
    pub fn default_per_page(mut self, per_page: u64) -> Self {
        self.per_page = per_page;
        self
    }

    #[must_use]
    pub fn empty_state_heading(mut self, heading: impl Into<String>) -> Self {
        self.empty_heading = Some(heading.into());
        self
    }

    /// The query for a table state. A column name from the request is used only when a
    /// column declares it sortable or searchable, so nothing else reaches SQL.
    pub fn query(&self, state: &TableState) -> ListQuery {
        let mut query = ListQuery {
            page: state.page.unwrap_or(1),
            per_page: state.per_page.filter(|size| self.page_options.contains(size)).unwrap_or(self.per_page),
            ..ListQuery::default()
        };

        if let Some(term) = state.search.as_deref().map(str::trim).filter(|term| !term.is_empty()) {
            let columns: Vec<String> = self.columns.iter().filter(|column| column.is_searchable()).map(|column| column.name().to_owned()).collect();

            if !columns.is_empty() {
                query.constraints.push(Constraint::Search(columns, term.to_owned()));
            }
        }

        query.sort = state
            .sort
            .as_ref()
            .and_then(|column| self.columns.iter().find(|candidate| candidate.is_sortable() && candidate.name() == column))
            .map(|column| (column.name().to_owned(), state.descending))
            .or_else(|| self.default_sort.clone());

        query.with = self
            .columns
            .iter()
            .filter_map(|column| column.name().split_once('.').map(|(relation, _)| relation.to_owned()))
            .collect();

        query
    }

    /// The table block of a list page (`TableSchema` in the contract).
    pub fn block(&self, scope: &Scope, state: &TableState, page: &Paginated, query: &ListQuery, model_label: &str, plural: &str, record_url: impl Fn(&Record) -> Option<String>) -> Value {
        let records: Vec<Value> = page
            .records
            .iter()
            .map(|record| {
                let mut cells = Map::new();

                for column in &self.columns {
                    cells.insert(column.name().to_owned(), column.cell(record, scope));
                }

                let mut row = json!({ "key": record.key, "cells": cells });
                let url = if self.record_url { record_url(record) } else { None };

                if let Some(url) = url {
                    row["url"] = json!(url);
                }

                let actions: Vec<Value> = self
                    .record_actions
                    .iter()
                    .filter(|action| action.is_visible_for(Some(record), scope))
                    .map(|action| action.schema_for(Some(record), scope))
                    .collect();

                if !actions.is_empty() {
                    row["actions"] = Value::Array(actions);
                }

                row
            })
            .collect();

        let per_page = query.per_page;
        let last_page = page.total.div_ceil(per_page).max(1);
        let current = query.page.min(last_page);
        let from = if page.total == 0 { 0 } else { (current - 1) * per_page + 1 };
        let to = if page.total == 0 { 0 } else { from + page.records.len() as u64 - 1 };

        let mut table = json!({
            "key": "table",
            "component": "table",
            "type": "Table",
            "modelLabel": model_label,
            "pluralModelLabel": plural,
            "columns": self.columns.iter().map(|column| column.schema(scope)).collect::<Vec<_>>(),
            "visibleColumns": self.columns.iter().map(|column| column.name()).collect::<Vec<_>>(),
            "filtersLayout": "dropdown",
            "recordActionsPosition": "after-columns",
            "records": records,
            "pagination": { "currentPage": current, "lastPage": last_page, "perPage": per_page, "total": page.total, "from": from, "to": to, "pageOptions": self.page_options },
            "searchable": self.columns.iter().any(|column| column.is_searchable()),
            "searchPlaceholder": self.search_placeholder.clone().unwrap_or_else(|| "Search".into()),
            "searchDebounce": 500,
            "emptyState": { "heading": self.empty_heading.clone().unwrap_or_else(|| format!("No {plural}")), "description": null, "icon": "inbox", "actions": null },
        });

        // The renderer reads its own state back: without `search` the box would empty itself.
        if let Some(term) = &state.search {
            table["search"] = json!(term);
        }

        if let Some((column, descending)) = &query.sort
            && state.sort.is_some()
        {
            table["sort"] = json!({ "column": column, "direction": if *descending { "desc" } else { "asc" } });
        }

        table
    }
}
