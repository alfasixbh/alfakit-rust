//! A table's state, from the query string as the renderer writes it (`search`, `sort`,
//! `direction`, `page`, `perPage`).

use std::collections::HashMap;

#[derive(Clone, Debug, Default)]
pub struct TableState {
    pub search: Option<String>,
    pub sort: Option<String>,
    pub descending: bool,
    pub page: Option<u64>,
    pub per_page: Option<u64>,
}

impl TableState {
    pub fn from_query(query: &HashMap<String, String>) -> Self {
        Self {
            search: query.get("search").map(|term| term.trim().to_owned()).filter(|term| !term.is_empty()),
            sort: query.get("sort").cloned().filter(|column| !column.is_empty()),
            descending: query.get("direction").is_some_and(|direction| direction == "desc"),
            page: query.get("page").and_then(|page| page.parse().ok()).filter(|page| *page > 0),
            per_page: query.get("perPage").and_then(|size| size.parse().ok()),
        }
    }
}
