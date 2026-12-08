//! A table's state, from the query string as the renderer writes it (`search`, `sort`,
//! `direction`, `page`, `perPage`, `filters[…]`, `columnSearch[…]`, `columns[]`, `group`,
//! `groupDirection`, `reordering`), prefixed with the table's query-string identifier when it
//! has one (`posts_search`).

use std::collections::HashMap;

use serde_json::{Map, Value};

use super::support::{list_items, parse_query, value_text};

/// The state keys whose presence in the request counts (`present`): session persistence
/// restores only the absent ones.
pub const STATE_KEYS: [&str; 8] = ["search", "sort", "filters", "columnSearch", "group", "groupDirection", "perPage", "columns"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableState {
    pub search: Option<String>,
    pub sort: Option<String>,
    /// `asc` or `desc` when the request names one.
    pub direction: Option<String>,
    /// Per filter name, the filter's form state (`{"value": "draft"}`).
    pub filters: Map<String, Value>,
    /// Per column name, the column's own search.
    pub column_searches: Map<String, Value>,
    pub page: u64,
    /// A number or `all`.
    pub per_page: Option<String>,
    /// The toggleable columns shown, when the request names them.
    pub toggled_columns: Option<Vec<String>>,
    /// An Inertia partial reload: a `deferLoading()` table loads its records.
    pub load_deferred: bool,
    /// The group (`Some("")`: explicitly none).
    pub group: Option<String>,
    pub group_direction: Option<String>,
    /// The state keys the request carried, even empty.
    pub present: Vec<String>,
    pub reordering: bool,
    /// The list tab (`activeTab`), part of the selection fingerprint.
    pub active_tab: Option<String>,
    /// The filters came from the session, not the request.
    pub filters_restored: bool,
}

impl TableState {
    /// The state from a raw query string (`?search=a&filters[status][value]=draft`).
    pub fn from_query_string(query: &str, identifier: Option<&str>) -> Self {
        Self::from_map(&parse_query(query), identifier)
    }

    /// The state from a flat query map (no nested filters); kept for simple callers.
    pub fn from_query(query: &HashMap<String, String>) -> Self {
        let map: Map<String, Value> = query.iter().map(|(key, value)| (key.clone(), Value::String(value.clone()))).collect();

        Self::from_map(&map, None)
    }

    /// The state from a parsed query string.
    pub fn from_map(query: &Map<String, Value>, identifier: Option<&str>) -> Self {
        let key = |name: &str| match identifier {
            Some(identifier) => format!("{identifier}_{name}"),
            None => name.to_owned(),
        };
        let scalar = |name: &str| query.get(&key(name)).and_then(scalar_value);
        let direction = scalar("direction").map(|direction| direction.to_lowercase()).filter(|direction| direction == "asc" || direction == "desc");
        let group_direction = scalar("groupDirection").map(|direction| direction.to_lowercase()).filter(|direction| direction == "asc" || direction == "desc");

        // `?filters[0][value]=x` and `?filters[status]=draft` are not filter state.
        let filters = match query.get(&key("filters")) {
            Some(Value::Object(filters)) => filters
                .iter()
                .filter(|(name, value)| !name.chars().all(|character| character.is_ascii_digit()) && value.is_object())
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect(),
            _ => Map::new(),
        };

        let column_searches = match query.get(&key("columnSearch")) {
            Some(Value::Object(searches)) => searches
                .iter()
                .filter(|(name, _)| !name.chars().all(|character| character.is_ascii_digit()))
                .filter_map(|(name, value)| scalar_value(value).map(|text| (name.clone(), text.trim().to_owned())))
                .filter(|(_, text)| !text.is_empty())
                .map(|(name, text)| (name, Value::String(text)))
                .collect(),
            _ => Map::new(),
        };

        let toggled_columns = query
            .get(&key("columns"))
            .map(|columns| list_items(columns).iter().filter(|value| !value.is_object() && !value.is_array()).map(value_text).filter(|text| !text.is_empty()).collect());

        Self {
            search: scalar("search").map(|search| search.trim().to_owned()).filter(|search| !search.is_empty()),
            sort: scalar("sort").filter(|sort| !sort.is_empty()),
            direction,
            filters,
            column_searches,
            page: scalar("page").and_then(|page| page.trim().parse::<f64>().ok()).map_or(1, |page| page.max(1.0) as u64),
            per_page: scalar("perPage").filter(|size| !size.is_empty()),
            toggled_columns,
            load_deferred: false,
            group: query.contains_key(&key("group")).then(|| scalar("group").unwrap_or_default().trim().to_owned()),
            group_direction,
            present: STATE_KEYS.iter().filter(|name| query.contains_key(&key(name))).map(|name| (*name).to_owned()).collect(),
            reordering: scalar("reordering").is_some_and(|value| matches!(value.trim().to_ascii_lowercase().as_str(), "1" | "true" | "on" | "yes")),
            active_tab: scalar("activeTab").filter(|tab| !tab.is_empty()),
            filters_restored: false,
        }
    }

    /// Marks an Inertia partial reload (`X-Inertia-Partial-Component`).
    #[must_use]
    pub fn partial_reload(mut self, partial: bool) -> Self {
        self.load_deferred = partial;
        self
    }

    pub fn is_present(&self, key: &str) -> bool {
        self.present.iter().any(|present| present == key)
    }

    /// `true` when the request asks for descending order.
    pub fn descending(&self) -> bool {
        self.direction.as_deref() == Some("desc")
    }
}

fn scalar_value(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(_) | Value::Bool(_) => Some(value_text(value)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_query_string() {
        let state = TableState::from_query_string("posts_search=a&posts_sort=title&posts_direction=desc&posts_perPage=2&posts_page=2&search=ignored", Some("posts"));

        assert_eq!(state.search.as_deref(), Some("a"));
        assert_eq!(state.sort.as_deref(), Some("title"));
        assert!(state.descending());
        assert_eq!(state.page, 2);
        assert_eq!(state.per_page.as_deref(), Some("2"));

        let state = TableState::from_query_string("filters[status]=draft&filters[0][value]=x&filters[is_published][value]=1&columns=&group=", None);

        assert_eq!(Value::Object(state.filters.clone()), serde_json::json!({"is_published": {"value": "1"}}));
        assert_eq!(state.toggled_columns, Some(Vec::new()));
        assert_eq!(state.group.as_deref(), Some(""));
        assert_eq!(state.present, vec!["filters", "group", "columns"]);
    }
}
