//! The panel's routes: the list, create and edit pages of every resource, and the internal
//! endpoints the renderer calls (`_alfakit/actions`, `_alfakit/actions/modal`).

use std::collections::HashMap;

use laravel::axum::extract::Query as RawQuery;
use laravel::db::{self, Values, col};
use laravel::http::{IntoResponse, Redirect, Response, StatusCode};
use laravel::inertia::{Inertia, ValidationErrors};
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use super::panel::{Panel, current};
use super::schema::Kind;
use super::token::{Context, Rejection};
use super::{Resource, headline};
use crate::models::User;

const COMPONENT: &str = "Alfakit/Page";

/// Registers the panel's routes on the `web` router.
pub fn routes(route: &mut Router) {
    let panel = current();
    let base = format!("/{}", panel.path);

    route.get(&base, dashboard);
    route.post(&format!("{base}/logout"), logout);
    route.post(&format!("{base}/_alfakit/actions"), action);
    route.get(&format!("{base}/_alfakit/actions/modal"), modal);
    route.get(&format!("{base}/{{resource}}"), list);
    route.get(&format!("{base}/{{resource}}/create"), create);
    route.get(&format!("{base}/{{resource}}/{{record}}/edit"), edit);
}

// ---------------------------------------------------------------- pages

async fn dashboard() -> Redirect {
    let panel = current();
    let first = panel.resources.first().map(|resource| resource.slug()).unwrap_or_default();

    Redirect::to(panel.url(first))
}

async fn list(
    Authenticated(user): Authenticated<User>,
    Params(slug): Params<String>,
    RawQuery(query): RawQuery<HashMap<String, String>>,
    inertia: Inertia,
) -> laravel::Result<Response> {
    let panel = current();
    let resource = panel.find(&slug).or_abort(404)?;
    let columns = resource.columns();

    // The table's state, from the query string as the renderer writes it.
    let search = query.get("search").map(|term| term.trim().to_owned()).filter(|term| !term.is_empty());
    let (default_column, default_direction) = resource.default_sort();
    // A column name from the request is used only when the resource declares it sortable.
    let sort = query
        .get("sort")
        .and_then(|name| columns.iter().find(|column| column.sortable && column.name == name))
        .map(|column| column.name);
    let direction = match query.get("direction").map(String::as_str) {
        Some("desc") => "desc",
        Some("asc") => "asc",
        _ if sort.is_none() => default_direction,
        _ => "asc",
    };
    let per_page = resource.per_page();
    let requested_page = query.get("page").and_then(|page| page.parse::<u64>().ok()).unwrap_or(1).max(1);

    let mut builder = db::table(resource.table());

    if let Some(term) = &search {
        let condition = columns
            .iter()
            .filter(|column| column.searchable)
            .map(|column| col(column.name).contains(term))
            .reduce(|any, condition| any | condition);

        if let Some(condition) = condition {
            builder = builder.filter(condition);
        }
    }

    let total = builder.count().await?;
    let last_page = total.div_ceil(per_page).max(1);
    let page = requested_page.min(last_page);
    let order = col(sort.unwrap_or(default_column));
    let order = if direction == "desc" { order.desc() } else { order.asc() };
    let rows = builder
        .order_by(order)
        .limit(per_page)
        .offset((page - 1) * per_page)
        .into_query()
        .select()
        .await?;

    let mut records = Vec::with_capacity(rows.len());

    for row in &rows {
        let key: i64 = row.try_get("id")?;
        let mut cells = Map::new();

        for column in &columns {
            cells.insert(column.name.to_owned(), json!({ "state": read(row, column.name, column.kind)? }));
        }

        let edit_url = panel.url(&format!("{}/{key}/edit", resource.slug()));

        records.push(json!({
            "key": key,
            "url": edit_url,
            "cells": cells,
            "actions": [
                { "type": "Action", "name": "edit", "label": "Edit", "icon": "pencil", "iconPosition": "before", "color": "primary", "url": edit_url, "record": key },
                { "type": "Action", "name": "delete", "label": "Delete", "icon": "trash-2", "iconPosition": "before", "color": "danger", "hasModal": true, "hasAction": true, "record": key },
            ],
        }));
    }

    let from = if total == 0 { 0 } else { (page - 1) * per_page + 1 };
    let to = (from + records.len() as u64).saturating_sub(1).max(from);
    let plural = resource.plural_model_label();
    let list_url = panel.url(slug.as_str());
    let token = Context::new(&slug, "list", None, user.id).seal()?;

    let mut table = json!({
        "key": "table",
        "component": "table",
        "type": "Table",
        "modelLabel": resource.model_label(),
        "pluralModelLabel": plural,
        "columns": columns.iter().map(super::schema::Column::to_schema).collect::<Vec<_>>(),
        "visibleColumns": columns.iter().map(|column| column.name).collect::<Vec<_>>(),
        "filtersLayout": "dropdown",
        "recordActionsPosition": "after-columns",
        "records": records,
        "pagination": { "currentPage": page, "lastPage": last_page, "perPage": per_page, "total": total, "from": from, "to": if total == 0 { 0 } else { to }, "pageOptions": [per_page] },
        "searchable": columns.iter().any(|column| column.searchable),
        "searchPlaceholder": "Search",
        "searchDebounce": 500,
        "emptyState": { "heading": format!("No {plural}"), "description": null, "icon": "inbox", "actions": null },
    });

    // The renderer reads its own state back: without `search` the box would empty itself.
    if let Some(term) = &search {
        table["search"] = json!(term);
    }
    if let Some(column) = sort {
        table["sort"] = json!({ "column": column, "direction": direction });
    }

    let title = headline(plural);
    let page = json!({
        "class": format!("{}/list", resource.slug()),
        "layout": "app",
        "title": title,
        "heading": title,
        "breadcrumbs": [{ "label": title, "url": list_url }, { "label": "List" }],
        "headerActions": [{
            "type": "Action", "name": "create", "label": format!("New {}", resource.model_label()),
            "color": "primary", "variant": "button", "url": panel.url(&format!("{}/create", resource.slug())),
        }],
        "content": [table],
        "token": token,
    });

    render(&inertia, panel, &user, &request_url(&list_url, &query), page)
}

async fn create(
    Authenticated(user): Authenticated<User>,
    Params(slug): Params<String>,
    inertia: Inertia,
) -> laravel::Result<Response> {
    let panel = current();
    let resource = panel.find(&slug).or_abort(404)?;
    let state: Map<String, Value> = resource.fields().iter().map(|field| (field.name.to_owned(), field.default_state())).collect();
    let title = format!("Create {}", resource.model_label());
    let list_url = panel.url(slug.as_str());

    let page = json!({
        "class": format!("{}/create", resource.slug()),
        "layout": "app",
        "title": title,
        "heading": title,
        "breadcrumbs": [{ "label": headline(resource.plural_model_label()), "url": list_url }, { "label": "Create" }],
        "content": [form(resource, "create", state, "create", "Create", &list_url)],
        "token": Context::new(&slug, "create", None, user.id).seal()?,
    });

    render(&inertia, panel, &user, &panel.url(&format!("{slug}/create")), page)
}

async fn edit(
    Authenticated(user): Authenticated<User>,
    Params((slug, record)): Params<(String, i64)>,
    inertia: Inertia,
) -> laravel::Result<Response> {
    let panel = current();
    let resource = panel.find(&slug).or_abort(404)?;
    let row = db::table(resource.table())
        .filter(col("id").eq(record))
        .into_query()
        .select_one()
        .await?
        .or_abort(404)?;

    let mut state = Map::new();
    for field in resource.fields() {
        state.insert(field.name.to_owned(), read(&row, field.name, field.kind())?);
    }

    let name = read(&row, resource.title_column(), Kind::Text)?.as_str().unwrap_or_default().to_owned();
    let title = format!("Edit {name}");
    let list_url = panel.url(slug.as_str());

    let page = json!({
        "class": format!("{}/edit", resource.slug()),
        "layout": "app",
        "title": title,
        "heading": title,
        "breadcrumbs": [{ "label": headline(resource.plural_model_label()), "url": list_url }, { "label": name }, { "label": "Edit" }],
        "content": [form(resource, "edit", state, "save", "Save changes", &list_url)],
        "token": Context::new(&slug, "edit", Some(record), user.id).seal()?,
        "record": record,
    });

    render(&inertia, panel, &user, &panel.url(&format!("{slug}/{record}/edit")), page)
}

fn form(resource: &dyn Resource, operation: &str, state: Map<String, Value>, action: &str, label: &str, cancel_url: &str) -> Value {
    json!({
        "type": "Form",
        "key": "form",
        "component": "form",
        "operation": operation,
        "components": resource.fields().iter().map(super::schema::Field::to_schema).collect::<Vec<_>>(),
        "state": state,
        "columns": { "default": 1, "lg": 2 },
        "actions": [
            { "type": "Action", "name": action, "label": label, "color": "primary", "variant": "button", "hasAction": true, "keyBindings": ["mod+s"] },
            { "type": "Action", "name": "cancel", "label": "Cancel", "color": "gray", "variant": "button", "url": cancel_url },
        ],
    })
}

fn render(inertia: &Inertia, panel: &Panel, user: &User, url: &str, page: Value) -> laravel::Result<Response> {
    Ok(inertia
        .render(
            COMPONENT,
            json!({
                "alfakit": panel.shared(url, user),
                "page": page,
                "alfakitAppearance": "system",
                "alfakitSidebarOpen": null,
            }),
        )
        .into_response())
}

fn request_url(path: &str, query: &HashMap<String, String>) -> String {
    if query.is_empty() {
        return path.to_owned();
    }

    let mut pairs: Vec<_> = query.iter().collect();
    pairs.sort();

    let encoded: Vec<String> = pairs.iter().map(|(key, value)| format!("{}={}", urlencode(key), urlencode(value))).collect();

    format!("{path}?{}", encoded.join("&"))
}

fn urlencode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// A column of a row as JSON, by the kind the resource declares for it.
fn read(row: &laravel::db::AnyRow, name: &str, kind: Kind) -> laravel::Result<Value> {
    Ok(match kind {
        Kind::Bool => json!(row.try_get::<Option<bool>>(name)?.unwrap_or(false)),
        Kind::Text => json!(row.try_get::<Option<String>>(name)?),
    })
}

// ---------------------------------------------------------------- internal endpoints

fn rejected(rejection: Rejection) -> laravel::Error {
    match rejection {
        Rejection::Invalid => laravel::abort(400),
        Rejection::WrongUser => laravel::abort(403),
        Rejection::Expired => laravel::abort(419),
    }
}

/// `POST _alfakit/actions`: runs a page or row action, as an Inertia visit.
async fn action(
    Authenticated(user): Authenticated<User>,
    inertia: Inertia,
    Json(body): Json<Value>,
) -> laravel::Result<Response> {
    let panel = current();
    let context = Context::open(body["token"].as_str(), user.id).map_err(rejected)?;
    let resource = panel.find(&context.resource).or_abort(404)?;
    let action = body["action"].as_str().unwrap_or_default();

    match (context.page.as_str(), action) {
        ("create", "create") => {
            let values = match validated(resource, &body["data"]) {
                Ok(values) => values,
                Err(errors) => return Ok(inertia.back_with_errors(errors).into_response()),
            };
            let now = laravel::now();
            let id = db::table(resource.table())
                .insert_get_id(values.set("created_at", now.clone()).set("updated_at", now), "id")
                .await?;

            notify(&inertia, action, "Created");

            Ok(Redirect::to(panel.url(&format!("{}/{id}/edit", resource.slug()))).into_response())
        }
        ("edit", "save") => {
            let record = context.record.or_abort(400)?;
            let values = match validated(resource, &body["data"]) {
                Ok(values) => values,
                Err(errors) => return Ok(inertia.back_with_errors(errors).into_response()),
            };

            db::table(resource.table())
                .filter(col("id").eq(record))
                .update(values.set("updated_at", laravel::now()))
                .await?;

            notify(&inertia, action, "Saved");

            Ok(inertia.back().into_response())
        }
        ("list", "delete") => {
            // A row action names its record; the token only says which list it came from.
            let record = body["record"].as_i64().or_abort(400)?;

            db::table(resource.table()).filter(col("id").eq(record)).delete().await?;
            notify(&inertia, action, "Deleted");

            Ok(inertia.back().into_response())
        }
        _ => Err(laravel::abort(404)),
    }
}

/// Checks every field. The errors are keyed by state path, as the form shows them.
fn validated(resource: &dyn Resource, data: &Value) -> Result<Values, ValidationErrors> {
    let mut values = Values::new();
    let mut errors = ValidationErrors::new();

    for field in resource.fields() {
        match field.validate(data.get(field.name)) {
            Ok(Value::Bool(flag)) => values = values.set(field.name, flag),
            Ok(Value::String(text)) => values = values.set(field.name, text),
            Ok(_) => values = values.set(field.name, None::<String>),
            Err(message) => {
                errors.add(field.name, message);
            }
        }
    }

    if errors.is_empty() { Ok(values) } else { Err(errors) }
}

/// The toast and the action result the next page carries in its `flash`.
fn notify(inertia: &Inertia, action: &str, title: &str) {
    let id = format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|time| time.as_nanos()).unwrap_or_default());

    inertia.flash(
        "alfakitNotifications",
        json!([{ "id": id, "title": title, "status": "success", "icon": "circle-check", "iconColor": "success", "duration": 6000, "format": "alfakit" }]),
    );
    inertia.flash("alfakitAction", json!({ "name": action, "status": "success", "closeModal": true }));
}

/// `GET _alfakit/actions/modal`: the confirmation of a row's delete action.
async fn modal(
    Authenticated(user): Authenticated<User>,
    RawQuery(query): RawQuery<HashMap<String, String>>,
) -> laravel::Result<Response> {
    let panel = current();
    let context = Context::open(query.get("token").map(String::as_str), user.id).map_err(rejected)?;
    let resource = panel.find(&context.resource).or_abort(404)?;
    let record = query.get("record").and_then(|record| record.parse::<i64>().ok()).or_abort(400)?;

    if context.page != "list" || query.get("action").map(String::as_str) != Some("delete") {
        return Err(laravel::abort(404));
    }

    let row = db::table(resource.table())
        .filter(col("id").eq(record))
        .into_query()
        .select_one()
        .await?
        .or_abort(404)?;
    let name = read(&row, resource.title_column(), Kind::Text)?.as_str().unwrap_or_default().to_owned();

    Ok(Json(json!({
        "name": "delete", "heading": format!("Delete {name}"), "description": "Are you sure you would like to do this?",
        "icon": "trash-2", "iconColor": "danger", "width": "sm", "autofocus": true, "closeByClickingAway": true,
        "closeByEscaping": true, "closeButton": true, "submitLabel": "Delete", "cancelLabel": "Cancel",
        "submitColor": "danger", "requiresConfirmation": true, "record": record,
    }))
    .into_response())
}

async fn logout(auth: laravel::auth::Auth<User>) -> laravel::Result<Response> {
    auth.logout().await?;

    Ok(Redirect::to(current().url("login")).with_status(StatusCode::SEE_OTHER).into_response())
}
