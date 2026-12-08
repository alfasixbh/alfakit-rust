//! The endpoints of live forms (the PHP package's `SchemaController`):
//!
//! - `POST _alfakit/schema/refresh` `{token, component, state, path, old}`: runs the
//!   `afterStateUpdated` callbacks of the field at `path` with the browser's state, rebuilds the
//!   form for the new state and answers with the whole form (`FormPayload`: components, state,
//!   columns). Fingerprints are ignored: the client merges full responses.
//! - `GET _alfakit/schema/options` `?token&component&path&search` (or `values[n]`, or icon
//!   pickers' `set` and `page`): options of a searchable select, labels of chosen values, or a
//!   page of icons.
//!
//! Both act on the page the context token names (a resource's create or edit page) and
//! authorise like the page itself.

use std::collections::HashMap;
use std::sync::Arc;

use laravel::axum::extract::Query as RawQuery;
use laravel::http::{IntoResponse, Json, Response};
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use super::{authorize, rejected, scope_for};
use crate::forms::{Form, OptionsQuery, OptionsSearch, StateUpdate, state};
use crate::panel::{HasPanelUser, Panel};
use crate::resource::{Ability, Resource};
use crate::scope::{Operation, PanelUser, Scope};
use crate::token::Context;

/// Registers the schema endpoints in the panel's route group.
pub(super) fn routes<U: HasPanelUser>(route: &mut Router, panel: &Arc<Panel<U>>) {
    let p = panel.clone();
    route.post("/_alfakit/schema/refresh", move |Authenticated(user): Authenticated<U>, Json(body): Json<Value>| {
        let p = p.clone();
        async move { refresh(&p, user.panel_user(), body).await }
    });

    let p = panel.clone();
    route.get("/_alfakit/schema/options", move |Authenticated(user): Authenticated<U>, RawQuery(query): RawQuery<HashMap<String, String>>| {
        let p = p.clone();
        async move { options(&p, user.panel_user(), query).await }
    });
}

/// The resource, scope and form of the page a token names, for the browser's state.
async fn page_form<U: HasPanelUser>(panel: &Panel<U>, user: PanelUser, token: Option<&str>, sent: Map<String, Value>) -> laravel::Result<(Arc<dyn Resource>, Scope, Form)> {
    let context = Context::open(token, &panel.id, &user.key).map_err(rejected)?;
    let resource = panel.find(context.resource.as_deref().unwrap_or_default()).or_abort(404)?.clone();
    let mut scope = scope_for(panel, user);

    match context.page.as_str() {
        "create" => {
            scope = scope.with_operation(Operation::Create);
            authorize(resource.as_ref(), Ability::Create, &scope).await?;
        }
        "edit" => {
            let key = context.record.clone().or_abort(400)?;
            let record = resource.source().find(key, Vec::new()).await?.or_abort(404)?;
            scope = scope.with_operation(Operation::Edit).with_record(record);
            authorize(resource.as_ref(), Ability::Update, &scope).await?;
        }
        _ => return Err(laravel::abort(404)),
    }

    let (scope, form) = build(resource.as_ref(), scope, sent).await?;

    Ok((resource, scope, form))
}

/// Builds the form for the sent state: fields the browser doesn't have yet (just shown) start
/// from the server's value, read-only and disabled fields keep it.
async fn build(resource: &dyn Resource, scope: Scope, sent: Map<String, Value>) -> laravel::Result<(Scope, Form)> {
    let draft = scope.clone().with_state(sent.clone());
    let form = resource.form(&draft);
    form.load_options(resource.source().as_ref(), &draft).await?;

    let server = form.server_state(&draft);
    let mut current = sent;

    for field in form.fields(&draft) {
        let path = field.state_path();
        let keep_server = field.is_read_only(&draft) || field.is_disabled(&draft) || state::get_path(&current, path).is_none();

        if keep_server {
            state::set_path(&mut current, path, state::get_path(&server, path).cloned().unwrap_or(Value::Null));
        }
    }

    let scope = scope.with_state(current);
    let form = resource.form(&scope);
    form.load_options(resource.source().as_ref(), &scope).await?;

    Ok((scope, form))
}

async fn refresh<U: HasPanelUser>(panel: &Arc<Panel<U>>, user: PanelUser, body: Value) -> laravel::Result<Response> {
    let sent = body["state"].as_object().cloned().unwrap_or_default();
    let (resource, scope, form) = page_form(panel, user, body["token"].as_str(), sent).await?;
    let path = body["path"].as_str().unwrap_or_default().to_owned();

    if path.is_empty() {
        return Ok(Json(form.payload(&scope)).into_response());
    }

    let Some(field) = form.field_at(&path, &scope) else {
        return Ok(Json(form.payload(&scope)).into_response());
    };

    if field.is_disabled(&scope) || field.is_read_only(&scope) {
        return Ok(Json(form.payload(&scope)).into_response());
    }

    let old = match body.get("old") {
        Some(old) => old.clone(),
        None => state::get_path(&form.server_state(&scope), &path).cloned().unwrap_or(Value::Null),
    };
    let mut current = scope.state.clone();

    field.after_state_updated(&mut StateUpdate::new(&mut current, &scope, path, old));

    // Conditions may depend on what the callbacks set: build the form again for the new state.
    let (scope, form) = build(resource.as_ref(), scope.clone(), current).await?;

    Ok(Json(form.payload(&scope)).into_response())
}

async fn options<U: HasPanelUser>(panel: &Arc<Panel<U>>, user: PanelUser, query: HashMap<String, String>) -> laravel::Result<Response> {
    let sent = query.get("state").and_then(|text| serde_json::from_str::<Value>(text).ok()).and_then(|value| value.as_object().cloned()).unwrap_or_default();
    let (resource, scope, form) = page_form(panel, user, query.get("token").map(String::as_str), sent).await?;
    let path = query.get("path").cloned().unwrap_or_default();
    let field = form.fields(&scope).into_iter().find(|field| field.state_path() == path).or_abort(404)?;

    let mut values: Vec<(usize, Value)> = query
        .iter()
        .filter_map(|(key, value)| {
            let index = key.strip_prefix("values[")?.strip_suffix(']')?.parse::<usize>().ok()?;
            Some((index, json!(value)))
        })
        .collect();

    if !values.is_empty() || query.contains_key("values") {
        values.sort_by_key(|(index, _)| *index);
        let values: Vec<Value> = values.into_iter().map(|(_, value)| value).collect();

        return Ok(Json(json!({ "labels": field.option_labels(&values) })).into_response());
    }

    if field.is_disabled(&scope) {
        return Err(laravel::abort(403));
    }

    let search = OptionsQuery {
        search: query.get("search").cloned().unwrap_or_default(),
        set: query.get("set").cloned().filter(|set| !set.is_empty()),
        page: query.get("page").and_then(|page| page.parse().ok()).unwrap_or(1),
    };

    let results = match field.search_options(&search) {
        OptionsSearch::Unsupported => return Err(laravel::abort(404)),
        OptionsSearch::Json(value) => return Ok(Json(value).into_response()),
        OptionsSearch::Ready(results) => results,
        OptionsSearch::Relationship { name, limit } => {
            let search = Some(search.search).filter(|search| !search.is_empty());

            resource
                .source()
                .options(&name, search, limit)
                .await?
                .into_iter()
                .map(|(value, label)| (crate::forms::options::value_key(&value), label))
                .collect()
        }
    };

    let options: Vec<Value> = results.into_iter().map(|(value, label)| json!({ "value": value, "label": label })).collect();

    Ok(Json(json!({ "options": options })).into_response())
}
