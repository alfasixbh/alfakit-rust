//! The tables' side of the panel's HTTP layer: the list page's table (state from the query
//! string and the session), the internal endpoints the renderers call
//! (`_alfakit/table/cell`, `_alfakit/table/reorder`, `_alfakit/table/columns`), and bulk
//! actions on the action and modal endpoints.
//!
//! Every endpoint acts on the table the context token names (its resource's list page) and
//! reads records through it, so a request reaches only records the table lists.

use std::sync::Arc;

use laravel::auth::Authenticated;
use laravel::http::{IntoResponse, Json, Response, StatusCode};
use laravel::inertia::Inertia;
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use super::{authorize, rejected, scope_for};
use crate::actions::ActionOutcome;
use crate::panel::{HasPanelUser, Panel};
use crate::record::Record;
use crate::resource::{Ability, Resource};
use crate::scope::{PanelUser, Scope};
use crate::tables::support::{list_items, parse_query, sha1_hex, validate_bool, value_text};
use crate::tables::{BulkCall, Table, TableState};
use crate::token::Context;

/// Registers the table endpoints.
pub(super) fn routes<U: HasPanelUser>(route: &mut Router, panel: &Arc<Panel<U>>) {
    let p = panel.clone();
    route.post("/_alfakit/table/cell", move |Authenticated(user): Authenticated<U>, session: Session, headers: laravel::axum::http::HeaderMap, Json(body): Json<Value>| {
        let p = p.clone();
        async move { update_cell(&p, user.panel_user(), session, &headers, body).await }
    });

    let p = panel.clone();
    route.post("/_alfakit/table/reorder", move |Authenticated(user): Authenticated<U>, session: Session, headers: laravel::axum::http::HeaderMap, Json(body): Json<Value>| {
        let p = p.clone();
        async move { reorder(&p, user.panel_user(), session, &headers, body).await }
    });

    let p = panel.clone();
    route.post("/_alfakit/table/columns", move |Authenticated(user): Authenticated<U>, session: Session, headers: laravel::axum::http::HeaderMap, Json(body): Json<Value>| {
        let p = p.clone();
        async move { reorder_columns(&p, user.panel_user(), session, &headers, body).await }
    });
}

/// The resource's table for a scope, with the panel's defaults: record actions (Edit,
/// Delete), labels and the record URL (the edit page).
pub(super) fn table_for<U: HasPanelUser>(panel: &Arc<Panel<U>>, resource: &Arc<dyn Resource>, scope: &Scope, session: &Session, user: &PanelUser) -> Table {
    let mut table = resource.table(scope);
    table.record_actions = super::row_actions(panel, resource, &table);

    if table.model_label.is_none() {
        table.model_label = Some(resource.model_label().to_owned());
    }

    if table.plural_model_label.is_none() {
        table.plural_model_label = Some(resource.plural_model_label().to_owned());
    }

    if table.record_url.is_none() {
        let base = panel.url(resource.slug());
        table.record_url = Some(Arc::new(move |record: &Record| Some(format!("{base}/{}/edit", record.key_string()))));
    }

    if table.has_reorderable_columns() {
        let order: Vec<String> = session.get::<Vec<String>>(&column_order_key(panel, resource.slug(), user, &table)).unwrap_or_default();
        table = table.with_column_order(order);
    }

    table
}

/// The session key a table's state persists under.
fn persistence_key<U: HasPanelUser>(panel: &Panel<U>, slug: &str, user: &PanelUser, table: &Table) -> String {
    format!("alfakit.tables.{}.{}", panel.id(), sha1_hex(&["", &value_text(&user.key), slug, table.identifier().unwrap_or_default()].join("|")))
}

fn column_order_key<U: HasPanelUser>(panel: &Panel<U>, slug: &str, user: &PanelUser, table: &Table) -> String {
    format!("alfakit.tables.{}.columns", sha1_hex(&[panel.id(), &value_text(&user.key), slug, table.identifier().unwrap_or_default()].join("|")))
}

/// The table's state for a request: the query string's, with what the session keeps.
pub(super) fn table_state<U: HasPanelUser>(panel: &Panel<U>, slug: &str, user: &PanelUser, session: &Session, table: &Table, query: &str, partial: bool) -> TableState {
    let state = TableState::from_query_string(query, table.identifier()).partial_reload(partial);

    if table.persisted_state_keys().is_empty() {
        return state;
    }

    let key = persistence_key(panel, slug, user, table);
    let stored = session.get::<Value>(&key).and_then(|stored| stored.as_object().cloned());
    let (state, store) = table.apply_persisted_state(state, stored);

    if let Some(store) = store {
        session.put(&key, Value::Object(store));
    }

    state
}

/// Only the table-state keys of the page's query string (`tableQuery`), as the PHP
/// package's `TableQueryString::apply()` takes them.
fn table_query(body: &Value) -> String {
    let query = body.get("tableQuery").and_then(Value::as_str).unwrap_or_default().trim_start_matches('?');
    let state = ["sort", "direction", "search", "filters", "columnSearch", "columns", "perPage", "group", "groupDirection", "activeTab", "reordering", "view"];

    query
        .split('&')
        .filter(|pair| {
            let key = crate::tables::support::url_decode(pair.split('=').next().unwrap_or_default());
            let base = key.split('[').next().unwrap_or_default();
            let name = base.rsplit_once('_').filter(|(prefix, _)| !prefix.is_empty()).map_or(base, |(_, name)| name);

            state.contains(&base) || state.contains(&name)
        })
        .collect::<Vec<_>>()
        .join("&")
}

struct Resolved {
    resource: Arc<dyn Resource>,
    scope: Scope,
    slug: String,
}

fn resolve<U: HasPanelUser>(panel: &Arc<Panel<U>>, user: &PanelUser, body: &Value) -> laravel::Result<Resolved> {
    let context = Context::open(body.get("token").and_then(Value::as_str), panel.id(), &user.key).map_err(rejected)?;
    let slug = context.resource.clone().or_abort(404)?;
    let resource = panel.find(&slug).or_abort(404)?.clone();

    if context.page != "list" {
        return Err(laravel::abort(404));
    }

    if body.get("component").and_then(Value::as_str).is_some_and(|component| component != "table") {
        return Err(laravel::abort(404));
    }

    Ok(Resolved { resource, scope: scope_for(panel, user.clone()), slug })
}

fn wants_inertia(headers: &laravel::axum::http::HeaderMap) -> bool {
    headers.contains_key("x-inertia")
}

fn validation_error(message: String) -> Response {
    (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({ "message": message, "errors": { "state": [message] } }))).into_response()
}

/// `POST _alfakit/table/cell` `{token, component, record, column, state, tableQuery}`: an
/// inline edit (toggle, checkbox, text input, select columns). Answers `{state}`.
async fn update_cell<U: HasPanelUser>(panel: &Arc<Panel<U>>, user: PanelUser, session: Session, headers: &laravel::axum::http::HeaderMap, body: Value) -> laravel::Result<Response> {
    let Resolved { resource, scope, slug } = resolve(panel, &user, &body)?;
    let table = table_for(panel, &resource, &scope, &session, &user);
    let name = body.get("column").and_then(Value::as_str).unwrap_or_default();
    let column = table.column(name).filter(|column| !column.is_hidden(&scope)).or_abort(404)?;
    let editable = column.editable().or_abort(404)?;
    let key = body.get("record").filter(|key| matches!(key, Value::String(_) | Value::Number(_))).cloned().or_abort(404)?;
    let source = resource.source();

    // Soft-deleted rows are read-only: only records the table lists can be edited.
    let record = table.records_by_keys(&scope, source.as_ref(), vec![key]).await?.into_iter().find(|record| record.attributes.get("deleted_at").is_none_or(Value::is_null)).or_abort(404)?;
    let scope = scope.with_record(record.clone());

    authorize(resource.as_ref(), Ability::Update, &scope).await?;

    let raw = body.get("state").cloned().unwrap_or(Value::Null);
    let cell = crate::tables::Cell { record: &record, state: &column.state(&record, &scope, Default::default()), scope: &scope, row: Default::default() };

    if editable.is_disabled(&cell) {
        return Err(laravel::abort(403));
    }

    // A cell holds one value: arrays and objects only come from tampered requests.
    if matches!(raw, Value::Array(_) | Value::Object(_)) {
        return Err(laravel::abort(422));
    }

    let context = table.context(&scope, source.as_ref()).await?;

    if let Err(message) = column.validate_choice(&raw, &context) {
        return Ok(validation_error(message));
    }

    let state = editable.cast(raw);

    if !editable.rules.is_empty() {
        let rules = crate::validation::FieldRules { rules: editable.rules.iter().map(|rule| rule()).collect(), label: Some(column.base().label()), nullable: true };

        if let Err(errors) = crate::validation::validate(&Map::from_iter([("state".to_owned(), state.clone())]), vec![("state".into(), rules)]).await? {
            let message = errors.get("state").map(value_text).unwrap_or_default();
            return Ok(validation_error(message));
        }
    }

    for hook in &editable.before {
        hook(&state, &record);
    }

    match &editable.update_using {
        Some(save) => save(record.clone(), state.clone()).await?,
        None => source.update(record.key.clone(), Map::from_iter([(name.to_owned(), state.clone())])).await?,
    }

    for hook in &editable.after {
        hook(&state, &record);
    }

    let _ = slug;

    if wants_inertia(headers) {
        return Ok(laravel::http::Redirect::back().into_response());
    }

    Ok(Json(json!({ "state": state })).into_response())
}

/// `POST _alfakit/table/reorder` `{token, component, order[], tableQuery}`: the new order of
/// a `reorderable()` table's records.
async fn reorder<U: HasPanelUser>(panel: &Arc<Panel<U>>, user: PanelUser, session: Session, headers: &laravel::axum::http::HeaderMap, body: Value) -> laravel::Result<Response> {
    let Resolved { resource, scope, .. } = resolve(panel, &user, &body)?;
    let table = table_for(panel, &resource, &scope, &session, &user);

    authorize(resource.as_ref(), Ability::Update, &scope).await?;

    let order = body.get("order").map(list_items).unwrap_or_default();
    table.reorder_records(resource.source().as_ref(), order).await?;

    if wants_inertia(headers) {
        return Ok(laravel::http::Redirect::back().into_response());
    }

    Ok(Json(json!({ "ok": true })).into_response())
}

/// `POST _alfakit/table/columns` `{token, component, columns[]}`: the user's column order,
/// kept in the session.
async fn reorder_columns<U: HasPanelUser>(panel: &Arc<Panel<U>>, user: PanelUser, session: Session, headers: &laravel::axum::http::HeaderMap, body: Value) -> laravel::Result<Response> {
    let Resolved { resource, scope, slug } = resolve(panel, &user, &body)?;
    let table = table_for(panel, &resource, &scope, &session, &user);

    if !table.has_reorderable_columns() {
        return Err(laravel::abort(404));
    }

    let order = table.sanitize_column_order(&scope, &body.get("columns").map(list_items).unwrap_or_default());
    session.put(&column_order_key(panel, &slug, &user, &table), &order);

    if wants_inertia(headers) {
        return Ok(laravel::http::Redirect::back().into_response());
    }

    Ok(Json(json!({ "columns": order })).into_response())
}

// ---------------------------------------------------------------- bulk actions

/// Whether an action request is a bulk action's (`bulk`, `records` or `allRecords`).
pub(super) fn is_bulk(body: &Value) -> bool {
    body.get("bulk").is_some_and(|bulk| validate_bool(bulk) || bulk.as_u64() == Some(1)) || body.get("records").is_some_and(|records| !records.is_null()) || body.get("allRecords").is_some_and(validate_bool)
}

/// The selected records of a bulk request: the posted keys, or every record matching the
/// page's filters and search; selectable ones only.
async fn selected_records(table: &Table, scope: &Scope, source: &dyn crate::DataSource, body: &Value) -> laravel::Result<Vec<Record>> {
    let records = if body.get("allRecords").is_some_and(|all| validate_bool(all) || all.as_u64() == Some(1)) {
        let state = TableState::from_query_string(&table_query(body), table.identifier());
        table.all_filtered_records(scope, &state, source).await?
    } else {
        let keys: Vec<Value> = body.get("records").map(list_items).unwrap_or_default().into_iter().filter(|key| matches!(key, Value::String(_) | Value::Number(_))).collect();
        table.records_by_keys(scope, source, keys).await?
    };

    Ok(records.into_iter().filter(|record| table.is_record_selectable(record)).collect())
}

/// Runs a bulk action of the list page's table (the action endpoint, `records` /
/// `allRecords`).
pub(super) async fn bulk_action<U: HasPanelUser>(panel: &Arc<Panel<U>>, user: PanelUser, session: &Session, inertia: &Inertia, resource: &Arc<dyn Resource>, name: &str, body: &Value) -> laravel::Result<Response> {
    let scope = scope_for(panel, user.clone());
    let table = table_for(panel, resource, &scope, session, &user);
    let action = table.bulk_action(name).or_abort(404)?.clone();

    if !table.is_selection_enabled() {
        return Err(laravel::abort(403));
    }

    let source = resource.source();
    let records = selected_records(&table, &scope, source.as_ref(), body).await?;

    if let Some(max) = table_max(&table)
        && records.len() as u64 > max
    {
        return Err(laravel::abort(422));
    }

    if matches!(name, "delete" | "forceDelete" | "restore") {
        for record in &records {
            authorize(resource.as_ref(), Ability::Delete, &scope.clone().with_record(record.clone())).await?;
        }
    }

    let handler = action.handler().or_abort(404)?.clone();
    let data = body.get("data").and_then(Value::as_object).cloned().unwrap_or_default();
    let outcome: ActionOutcome = handler(BulkCall { scope, records, data, source }).await?;

    super::notify(inertia, name, &outcome);

    if action.deselects_records() {
        inertia.flash("alfakitAction", json!({ "name": name, "status": "success", "closeModal": true, "deselectRecords": true }));
    }

    Ok(match outcome.redirect {
        Some(url) => laravel::http::Redirect::to(url).into_response(),
        None => inertia.back().into_response(),
    })
}

fn table_max(table: &Table) -> Option<u64> {
    table.max_selectable()
}

/// Whether a modal request is a bulk action's.
pub(super) fn is_bulk_query(query: &std::collections::HashMap<String, String>) -> bool {
    query.get("bulk").is_some_and(|bulk| bulk == "1" || bulk == "true") || query.keys().any(|key| key == "records" || key.starts_with("records["))
}

/// `GET _alfakit/actions/modal` of a bulk action.
pub(super) async fn bulk_modal<U: HasPanelUser>(panel: &Arc<Panel<U>>, user: PanelUser, session: &Session, query: &std::collections::HashMap<String, String>) -> laravel::Result<Response> {
    let raw: String = query.iter().map(|(key, value)| format!("{}={}", crate::tables::support::url_encode(key), crate::tables::support::url_encode(value))).collect::<Vec<_>>().join("&");
    let body = Value::Object(parse_query(&raw));
    let context = Context::open(body.get("token").and_then(Value::as_str), panel.id(), &user.key).map_err(rejected)?;
    let resource = panel.find(context.resource.as_deref().unwrap_or_default()).or_abort(404)?.clone();

    if context.page != "list" {
        return Err(laravel::abort(404));
    }

    let scope = scope_for(panel, user.clone());
    let table = table_for(panel, &resource, &scope, session, &user);
    let name = body.get("action").and_then(Value::as_str).unwrap_or_default();
    let action = table.bulk_action(name).filter(|action| action.has_modal()).or_abort(404)?;

    Ok(Json(action.modal_schema()).into_response())
}
