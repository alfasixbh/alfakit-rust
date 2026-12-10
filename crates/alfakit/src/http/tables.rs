//! The tables' side of the panel's HTTP layer: the list page's table (state from the query
//! string and the session), the internal endpoints the renderers call
//! (`_alfakit/table/cell`, `_alfakit/table/reorder`, `_alfakit/table/columns`), and bulk
//! actions on the action and modal endpoints.
//!
//! Every endpoint acts on the table the context token names (its resource's list page) and
//! reads records through it, so a request reaches only records the table lists.

use std::sync::Arc;

use laravel::axum::Extension;
use laravel::http::{IntoResponse, Json, Response, StatusCode};
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use super::{authorize, rejected, scope_for};
use crate::panel::{HasPanelUser, Panel, Visit};
use crate::record::Record;
use crate::resource::{Ability, Resource};
use crate::scope::{PanelUser, Scope};
use crate::tables::support::{list_items, sha1_hex, value_text};
use crate::tables::{Table, TableState};
use crate::token::Context;

/// Registers the table endpoints.
pub(super) fn routes<U: HasPanelUser>(route: &mut Router, panel: &Arc<Panel<U>>) {
    let p = panel.clone();
    route.post("/_alfakit/table/cell", move |Extension(visit): Extension<Visit>, session: Session, headers: laravel::axum::http::HeaderMap, Json(body): Json<Value>| {
        let p = p.clone();
        async move { update_cell(&p, &visit, session, &headers, body).await }
    });

    let p = panel.clone();
    route.post("/_alfakit/table/reorder", move |Extension(visit): Extension<Visit>, session: Session, headers: laravel::axum::http::HeaderMap, Json(body): Json<Value>| {
        let p = p.clone();
        async move { reorder(&p, &visit, session, &headers, body).await }
    });

    let p = panel.clone();
    route.post("/_alfakit/table/columns", move |Extension(visit): Extension<Visit>, session: Session, headers: laravel::axum::http::HeaderMap, Json(body): Json<Value>| {
        let p = p.clone();
        async move { reorder_columns(&p, &visit, session, &headers, body).await }
    });
}

/// The resource's table for a scope, with the panel's defaults: record actions (Edit,
/// Delete), labels and the record URL (the edit page).
pub(super) fn table_for<U: HasPanelUser>(panel: &Arc<Panel<U>>, resource: &Arc<dyn Resource>, scope: &Scope, session: &Session, user: &PanelUser) -> Table {
    let mut table = resource.table(scope);
    table.record_actions = super::row_actions(resource, &table, scope);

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

struct Resolved {
    resource: Arc<dyn Resource>,
    scope: Scope,
    slug: String,
}

fn resolve<U: HasPanelUser>(panel: &Arc<Panel<U>>, visit: &Visit, user: &PanelUser, body: &Value) -> laravel::Result<Resolved> {
    let context = Context::open(body.get("token").and_then(Value::as_str), panel.id(), &user.key).map_err(rejected)?;
    let slug = context.resource.clone().or_abort(404)?;
    let resource = super::top_level(panel, &slug)?;

    if context.page != "list" {
        return Err(laravel::abort(404));
    }

    if body.get("component").and_then(Value::as_str).is_some_and(|component| component != "table") {
        return Err(laravel::abort(404));
    }

    Ok(Resolved { resource, scope: scope_for(panel, visit), slug })
}

fn wants_inertia(headers: &laravel::axum::http::HeaderMap) -> bool {
    headers.contains_key("x-inertia")
}

fn validation_error(message: String) -> Response {
    (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({ "message": message, "errors": { "state": [message] } }))).into_response()
}

/// `POST _alfakit/table/cell` `{token, component, record, column, state, tableQuery}`: an
/// inline edit (toggle, checkbox, text input, select columns). Answers `{state}`.
async fn update_cell<U: HasPanelUser>(panel: &Arc<Panel<U>>, visit: &Visit, session: Session, headers: &laravel::axum::http::HeaderMap, body: Value) -> laravel::Result<Response> {
    let user = super::signed_in(visit);
    let Resolved { resource, scope, slug } = resolve(panel, visit, &user, &body)?;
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
        let rules = crate::validation::FieldRules { rules: editable.rules.iter().map(|rule| rule()).collect(), label: Some(column.base().label()), nullable: true, ..Default::default() };

        if let Err(errors) = crate::validation::validate_in(&scope.translator, &Map::from_iter([("state".to_owned(), state.clone())]), vec![("state".into(), rules)]).await? {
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
async fn reorder<U: HasPanelUser>(panel: &Arc<Panel<U>>, visit: &Visit, session: Session, headers: &laravel::axum::http::HeaderMap, body: Value) -> laravel::Result<Response> {
    let user = super::signed_in(visit);
    let Resolved { resource, scope, .. } = resolve(panel, visit, &user, &body)?;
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
async fn reorder_columns<U: HasPanelUser>(panel: &Arc<Panel<U>>, visit: &Visit, session: Session, headers: &laravel::axum::http::HeaderMap, body: Value) -> laravel::Result<Response> {
    let user = super::signed_in(visit);
    let Resolved { resource, scope, slug } = resolve(panel, visit, &user, &body)?;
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
