//! The action endpoints (PHP's `ActionController`):
//!
//! - `POST _alfakit/actions` runs an action: page header actions, table header, record and
//!   bulk actions (`records` / `allRecords`), nested modal actions (`parent>child`, with the
//!   parents' `mountedData`), with the modal form's `data` and `arguments`;
//! - `GET|POST _alfakit/actions/modal` describes its modal;
//! - `GET _alfakit/actions/download/{id}` serves a file a handler sent, once.
//!
//! The context token says which page the request comes from; the request only names the
//! component (`table`), the action path and the records, which are looked up again.

use std::sync::Arc;

use laravel::axum::http::HeaderMap;
use laravel::http::{IntoResponse, Json, Redirect, Response, StatusCode};
use laravel::inertia::Inertia;
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use super::{authorize, edit_url, row_actions, scope_for};
use crate::actions::{self, Action, ActionContext, ActionItem, ActionOwner, Download, EditAction, RunEnv, RunOutcome, RunRequest, RunStatus, ViewAction, text::sanitize_url};
use crate::notifications::Notifications;
use crate::panel::{HasPanelUser, Panel, Visit};
use crate::record::Record;
use crate::resource::{Ability, Resource};
use crate::scope::{Operation, PanelUser, Scope};
use crate::tables::TableState;
use crate::token::Context;

/// The session key the panel keeps a form's errors under for the next page. The panel's routes
/// run inside the application's own Inertia middleware too, which would take Inertia's error
/// bags first, so the panel hands its errors over itself and sends them in the page's props.
pub(super) const ERRORS_KEY: &str = "alfakit.errors";

/// How long a download link works.
const DOWNLOAD_SECONDS: i64 = 300;

fn rejected(rejection: crate::token::Rejection) -> laravel::Error {
    laravel::abort(rejection.status())
}

/// `1`, `"1"`, `true`, `"true"`, `"on"`, `"yes"`: Laravel's `$request->boolean()`.
fn truthy(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_i64() == Some(1),
        Some(Value::String(text)) => ["1", "true", "on", "yes"].contains(&text.as_str()),
        _ => false,
    }
}

fn object(value: Option<&Value>) -> Map<String, Value> {
    value.and_then(Value::as_object).cloned().unwrap_or_default()
}

fn scalar_keys(value: Option<&Value>) -> Vec<Value> {
    match value {
        Some(Value::Array(keys)) => keys.iter().filter(|key| key.is_string() || key.is_number()).cloned().collect(),
        _ => Vec::new(),
    }
}

/// The request's parameters, from a JSON body or a query string.
pub(super) struct Params {
    token: Option<String>,
    component: Option<String>,
    action: String,
    record: Option<Value>,
    records: Vec<Value>,
    all_records: bool,
    bulk: bool,
    data: Map<String, Value>,
    arguments: Map<String, Value>,
    mounted_data: Vec<Map<String, Value>>,
    password: Option<String>,
    table_query: Option<String>,
}

impl Params {
    pub(super) fn from_json(body: &Value) -> Self {
        Self {
            token: body.get("token").and_then(Value::as_str).map(str::to_owned),
            component: body.get("component").and_then(Value::as_str).filter(|component| !component.is_empty()).map(str::to_owned),
            action: body.get("action").and_then(Value::as_str).unwrap_or_default().to_owned(),
            record: body.get("record").filter(|record| record.is_string() || record.is_number()).cloned(),
            bulk: truthy(body.get("bulk")) || body.get("records").is_some(),
            records: scalar_keys(body.get("records")),
            all_records: truthy(body.get("allRecords")),
            data: object(body.get("data")),
            arguments: object(body.get("arguments")),
            mounted_data: body.get("mountedData").and_then(Value::as_array).map(|parents| parents.iter().map(|state| object(Some(state))).collect()).unwrap_or_default(),
            password: body.get(actions::PASSWORD_CONFIRMATION_INPUT).and_then(Value::as_str).map(str::to_owned),
            table_query: body.get("tableQuery").and_then(Value::as_str).map(str::to_owned),
        }
    }
}

impl Params {
    /// The parameters of a schema request about an action's modal form: `reference` is what
    /// follows `action:` in its `component` (`table.edit`, `relationManager:tags.attach`,
    /// `create`, `edit>preview`), the rest (record, selection, table query) is the request's.
    pub(super) fn for_action_form(body: &Value, reference: &str) -> Self {
        let mut params = Self::from_json(body);
        let (owner, path) = match reference.rsplit_once('.') {
            Some((owner, path)) => (Some(owner.to_owned()), path.to_owned()),
            None => (None, reference.to_owned()),
        };

        params.component = owner;
        params.action = path;
        params
    }
}

/// The action a request names, the context it runs in and the selected records.
struct Located {
    chain: Vec<Action>,
    context: ActionContext,
    records: Vec<Record>,
    /// The list the root action came from (to find a `replaceMountedAction` sibling).
    siblings: Vec<ActionItem>,
}

/// The owner of a custom page's actions: no records of its own.
pub(super) fn page_owner() -> Arc<ActionOwner> {
    Arc::new(ActionOwner::new("", "", Arc::new(crate::pages::NoRecords)))
}

/// The owner of a resource's actions: its labels, form, page URLs and authorisation.
pub(super) async fn resource_owner<U: HasPanelUser>(panel: &Arc<Panel<U>>, resource: &Arc<dyn Resource>, scope: &Scope, page_record: Option<Value>) -> Arc<ActionOwner> {
    let mut owner = ActionOwner::new(resource.model_label(), resource.plural_model_label(), resource.source());
    let base = panel.url(resource.slug());
    let form_resource = resource.clone();
    let can_resource = resource.clone();
    let has_view = resource.infolist(&scope.clone().with_operation(Operation::View)).is_some();

    owner.record_title_attribute = resource.record_title_attribute().map(str::to_owned);
    owner.form = Some(Arc::new(move |scope: &Scope| form_resource.form(scope)));
    owner.url = Some(Arc::new(move |page: &str, record: Option<&Record>| match (page, record) {
        ("index", _) => Some(base.clone()),
        ("create", _) => Some(format!("{base}/create")),
        ("edit", Some(record)) => Some(format!("{base}/{}/edit", record.key_string())),
        ("view", Some(record)) if has_view => Some(format!("{base}/{}", record.key_string())),
        _ => None,
    }));
    owner.can = Some(Arc::new(move |ability: Ability, scope: Scope| {
        let resource = can_resource.clone();
        Box::pin(async move { resource.can(ability, &scope).await })
    }));

    for ability in [Ability::ViewAny, Ability::Create, Ability::Delete, Ability::Restore, Ability::ForceDelete] {
        owner.abilities.push((ability, resource.can(ability, scope).await));
    }

    // A record's page: its header actions are authorised against the record. A table's rows
    // add their own record's answers (`ActionOwner::for_record`).
    if scope.record.is_some() {
        for ability in [Ability::View, Ability::Update, Ability::Replicate] {
            owner.abilities.push((ability, resource.can(ability, scope).await));
        }
    }

    owner.page_record = page_record;

    Arc::new(owner)
}

fn unresolved(action: &str, component: &str) -> laravel::Error {
    laravel::abort_with(404, format!("Action [{action}] could not be resolved for component [{component}]."))
}

/// Finds the action of a request on the token's page.
async fn locate<U: HasPanelUser>(panel: &Arc<Panel<U>>, visit: &Visit, session: &Session, context: &Context, params: &Params) -> laravel::Result<Located> {
    let user = &super::signed_in(visit);
    if params.action.is_empty() {
        return Err(laravel::abort_with(400, "Missing action name."));
    }

    // A custom page's header actions.
    if let Some(slug) = context.page.strip_prefix("page:") {
        let page = panel.find_page(slug).or_abort(404)?.clone();
        let scope = scope_for(panel, visit);

        if !page.can_access(&scope).await {
            return Err(laravel::abort(403));
        }

        let items: Vec<ActionItem> = page.header_actions(&scope).into_iter().map(Into::into).collect();
        let chain = actions::find(&items, &params.action)
            .filter(|chain| chain.first().is_some_and(|action| !action.is_bulk()))
            .ok_or_else(|| unresolved(&params.action, params.component.as_deref().unwrap_or("page")))?;

        return Ok(Located { chain, context: ActionContext::new(scope).with_owner(Some(page_owner())), records: Vec::new(), siblings: items });
    }

    if context.parent.is_some() {
        let component = params.component.as_deref().unwrap_or("page");

        if component != "table" {
            return Err(unresolved(&params.action, component));
        }

        let located = super::nested::locate(panel, context, visit).await?;

        return located_in(located, params).await;
    }

    let slug = context.resource.clone().or_abort(404)?;
    let resource = super::top_level(panel, &slug)?;
    let mut scope = scope_for(panel, visit);
    let mut page_record = None;

    if let Some(key) = &context.record {
        let record = resource.source().find(key.clone(), Vec::new()).await?.or_abort(404)?;
        scope = scope.with_record(record.clone());
        page_record = Some(record);
    }

    match context.page.as_str() {
        "create" => scope = scope.with_operation(Operation::Create),
        "edit" => scope = scope.with_operation(Operation::Edit),
        _ => {}
    }

    let owner = resource_owner(panel, &resource, &scope, page_record.as_ref().map(|record| record.key.clone())).await;
    let component = params.component.as_deref().unwrap_or("page");
    let mut action_context = ActionContext::new(scope.clone()).with_owner(Some(owner));

    let (items, record, records) = match component {
        "page" => {
            let mut items = Vec::new();

            // The edit page's View link and the view page's Edit link, as the pages show them.
            let view_scope = scope.clone().with_operation(Operation::View);

            if context.page == "edit" && resource.infolist(&view_scope).is_some() && resource.can(Ability::View, &view_scope).await {
                items.push(ViewAction::make().into());
            }

            if context.page == "view" && resource.can(Ability::Update, &scope).await {
                items.push(EditAction::make().into());
            }

            items.extend(resource.header_actions(&context.page, &scope));
            (items, page_record, Vec::new())
        }
        "table" if context.page == "list" => {
            let mut table = super::tables::table_for(panel, &resource, &scope, session, user);
            table.record_actions = row_actions(&resource, &table, &scope);

            if params.bulk {
                if !table.is_selection_enabled(&scope) {
                    return Err(laravel::abort(403));
                }

                let records = selected_records(&resource, &table, &scope, params).await?;

                if let Some(max) = table.max_selectable()
                    && records.len() as u64 > max
                {
                    return Err(laravel::abort(422));
                }

                (table.bulk_actions.clone(), None, records)
            } else if let Some(key) = &params.record {
                let record = resource.source().find(key.clone(), Vec::new()).await?.or_abort(404)?;
                // The row's action is authorised against its record, as the table showed it.
                let owner = action_context.owner.clone().or_abort(500)?;
                action_context = ActionContext::new(scope.clone()).with_owner(Some(owner.for_record(&scope, &record, &table.record_abilities()).await));

                (table.record_actions.clone(), Some(record), Vec::new())
            } else {
                (table.header_actions.clone(), None, Vec::new())
            }
        }
        manager if manager.starts_with(super::relation_managers::PREFIX) => {
            let located = super::relation_managers::locate(panel, context, visit, manager).await?;

            return located_in(located, params).await;
        }
        _ => return Err(unresolved(&params.action, component)),
    };

    let chain = actions::find(&items, &params.action)
        .filter(|chain| component == "page" || chain.first().is_some_and(|action| action.is_bulk() == params.bulk))
        .ok_or_else(|| unresolved(&params.action, component))?;

    Ok(Located { chain, context: action_context.with_record(record), records, siblings: items })
}

/// The action of a request in a relation manager's or nested resource's table.
async fn located_in(located: super::relation_managers::Located, params: &Params) -> laravel::Result<Located> {
    let mut context = ActionContext::new(located.scope.clone()).with_owner(Some(located.owner.clone()));
    let table = &located.table;

    let (items, record, records) = if params.bulk {
        if !table.is_selection_enabled(&located.scope) {
            return Err(laravel::abort(403));
        }

        let records = table.records_by_keys(&located.scope, located.related.as_ref(), params.records.clone()).await?;
        let records: Vec<Record> = records.into_iter().filter(|record| table.is_record_selectable(record)).collect();

        if let Some(max) = table.max_selectable()
            && records.len() as u64 > max
        {
            return Err(laravel::abort(422));
        }

        (table.bulk_actions.clone(), None, records)
    } else if let Some(key) = &params.record {
        let record = located.related.find(key.clone(), Vec::new()).await?.or_abort(404)?;
        // The row's action is authorised against its record, as the table showed it.
        context = ActionContext::new(located.scope.clone()).with_owner(Some(located.owner.for_record(&located.scope, &record, &table.record_abilities()).await));

        (table.record_actions.clone(), Some(record), Vec::new())
    } else {
        (table.header_actions.clone(), None, Vec::new())
    };

    let chain = actions::find(&items, &params.action)
        .filter(|chain| chain.first().is_some_and(|action| action.is_bulk() == params.bulk))
        .ok_or_else(|| unresolved(&params.action, params.component.as_deref().unwrap_or("table")))?;

    Ok(Located { chain, context: context.with_record(record), records, siblings: items })
}

/// Only the table-state keys of the page's query string (`tableQuery`, with or without its
/// `?`), as the PHP package's `TableQueryString::apply()` takes them.
fn table_query(query: &str) -> String {
    let state = ["sort", "direction", "search", "filters", "columnSearch", "columns", "perPage", "group", "groupDirection", "activeTab", "reordering", "view"];

    query
        .trim_start_matches('?')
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

/// The rows a bulk action runs on: the posted keys, or every row matching the table's filters
/// and search for "select all"; selectable rows only. Always looked up in the resource's own
/// data source.
async fn selected_records(resource: &Arc<dyn Resource>, table: &crate::tables::Table, scope: &Scope, params: &Params) -> laravel::Result<Vec<Record>> {
    let source = resource.source();

    let records = if params.all_records {
        let state = TableState::from_query_string(&table_query(params.table_query.as_deref().unwrap_or_default()), table.identifier());
        table.all_filtered_records(scope, &state, source.as_ref()).await?
    } else if params.records.is_empty() {
        Vec::new()
    } else {
        table.records_by_keys(scope, source.as_ref(), params.records.clone()).await?
    };

    Ok(records.into_iter().filter(|record| table.is_record_selectable(record)).collect())
}

/// Whether the request wants JSON rather than an Inertia visit.
fn wants_json(headers: &HeaderMap) -> bool {
    let inertia = headers.contains_key("x-inertia");
    let accepts_json = headers.get("accept").and_then(|accept| accept.to_str().ok()).is_some_and(|accept| accept.contains("json"));

    accepts_json && !inertia
}

fn json_errors(errors: &Map<String, Value>) -> Response {
    let message = errors.values().next().and_then(Value::as_str).unwrap_or("The given data was invalid.").to_owned();
    let errors: Map<String, Value> = errors.iter().map(|(key, value)| (key.clone(), json!([value]))).collect();

    (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({ "message": message, "errors": errors }))).into_response()
}

/// `POST _alfakit/actions`: runs an action, as an Inertia visit (or JSON).
pub(super) async fn action<U: HasPanelUser>(panel: &Arc<Panel<U>>, user: &U, visit: &Visit, session: Session, inertia: Inertia, headers: HeaderMap, body: Value) -> laravel::Result<Response> {
    let panel_user = user.panel_user();
    let params = Params::from_json(&body);
    let context = Context::open(params.token.as_deref(), &panel.id, &panel_user.key).map_err(rejected)?;

    // The create and edit pages' own form buttons.
    if params.component.as_deref().is_none_or(|component| component == "page") && matches!((context.page.as_str(), params.action.as_str()), ("create", "create") | ("edit", "save")) {
        return page_form(panel, visit, &context, &params, &session, &inertia).await;
    }

    let located = locate(panel, visit, &session, &context, &params).await?;
    let action = located.chain.last().or_abort(404)?.clone();

    if action.is_link(&located.context) {
        return Err(laravel::abort_with(400, format!("The [{}] action opens a URL and cannot be executed.", action.name())));
    }

    let notifications = Notifications::new();
    let env = RunEnv {
        session: Some(session.clone()),
        password_hash: user.auth_password().map(|hash| hash.as_str().to_owned()),
        rate_limit_key: format!("{}|{}|{}|user:{}", panel.id, context.resource.clone().unwrap_or_default(), context.page, panel_user.key),
        notifications: notifications.clone(),
        host: Some(host_of(&request_origin(&headers))),
    };
    let request =
        RunRequest { data: params.data.clone(), arguments: params.arguments.clone(), password: params.password.clone(), mounted_data: params.mounted_data.clone(), records: located.records.clone() };
    let outcome = actions::execute(&located.chain, located.context.clone(), request, &env).await?;
    let json = wants_json(&headers);

    if outcome.status == RunStatus::Invalid {
        return Ok(if json { json_errors(&outcome.errors) } else { back_with_errors(&session, &inertia, outcome.errors) });
    }

    if json {
        notifications.flash(&inertia);

        if let Some(download) = outcome.download {
            return Ok(file_response(download));
        }

        return Ok(Json(json!({ "result": outcome.result })).into_response());
    }

    let download = match &outcome.download {
        Some(download) => Some(store_download(panel, &panel_user, download).await?),
        None => None,
    };
    let replace = if outcome.redirects_itself { None } else { replacement(&located, &outcome) };

    notifications.flash(&inertia);

    if let Some(flash) = outcome.action_flash(replace, download) {
        inertia.flash("alfakitAction", flash);
    }

    Ok(match outcome.redirect.as_deref().and_then(sanitize_url) {
        Some(url) => follow(&inertia, &headers, &url),
        None => inertia.back().into_response(),
    })
}

/// The request's origin (`http://host:port`), from its `Host` header or a trusted proxy's
/// `X-Forwarded-Proto` / `X-Forwarded-Host` (the kernel drops untrusted proxies' ones).
fn request_origin(headers: &HeaderMap) -> String {
    let first = |name: &str| headers.get(name).and_then(|value| value.to_str().ok()).and_then(|value| value.split(',').next()).map(str::trim).filter(|value| !value.is_empty());
    let scheme = first("x-forwarded-proto").filter(|scheme| scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")).unwrap_or("http").to_ascii_lowercase();
    let host = first("x-forwarded-host").or_else(|| first("host")).unwrap_or("localhost");

    format!("{scheme}://{host}")
}

/// `example.com` of `https://example.com:8080`.
fn host_of(origin: &str) -> String {
    let authority = origin.split_once("://").map_or(origin, |(_, authority)| authority);

    match authority.rsplit_once(':') {
        Some((host, port)) if !authority.ends_with(']') && port.chars().all(|character| character.is_ascii_digit()) => host.to_owned(),
        _ => authority.to_owned(),
    }
}

/// Sends the browser to an action's redirect: an Inertia visit that leaves the request's origin
/// gets `409` with `X-Inertia-Location` (a full page load; an XHR visit there would be blocked by
/// CORS), anything else a `302`.
fn follow(inertia: &Inertia, headers: &HeaderMap, url: &str) -> Response {
    if needs_full_page_load(headers, url) {
        return inertia.location(url).into_response();
    }

    Redirect::to(url).into_response()
}

/// Whether an Inertia visit is sent to a URL off the request's origin (scheme, host or port).
fn needs_full_page_load(headers: &HeaderMap, url: &str) -> bool {
    headers.contains_key("x-inertia") && crate::html::is_external_redirect(url, &request_origin(headers))
}

/// `replaceMountedAction()`: the sibling that opens next, if the user may use it.
fn replacement(located: &Located, outcome: &RunOutcome) -> Option<Value> {
    let (name, arguments) = outcome.replace.clone()?;
    let mut path: Vec<&str> = located.chain[..located.chain.len().saturating_sub(1)].iter().map(Action::name).collect();
    path.push(&name);

    let chain = actions::find(&located.siblings, &path.join(&actions::PATH_SEPARATOR.to_string()))?;
    let next = chain.last()?;
    let context = located.context.clone().with_arguments(arguments.clone());

    if !next.is_visible(&context) || !next.is_authorized(&context) {
        return None;
    }

    Some(json!({
        "name": name,
        "arguments": if arguments.is_empty() { Value::Null } else { Value::Object(arguments) },
        "hasModal": next.has_modal(&context),
    }))
}

/// A handler's file as a response.
fn file_response(download: Download) -> Response {
    let disposition = format!("attachment; filename={}", download.name.replace(['"', '\r', '\n'], ""));

    (StatusCode::OK, [("content-type", download.content_type), ("content-disposition", disposition)], download.bytes).into_response()
}

/// Keeps a handler's file for a few minutes and returns its one-time link.
async fn store_download<U: HasPanelUser>(panel: &Panel<U>, user: &PanelUser, download: &Download) -> laravel::Result<String> {
    use laravel::time::ToSpan;

    let id = laravel::str::uuid().simple().to_string();
    let stored = json!({ "owner": user.key, "name": download.name, "type": download.content_type, "bytes": download.bytes });

    laravel::cache::put(&format!("alfakit-download:{id}"), stored, DOWNLOAD_SECONDS.seconds()).await?;

    Ok(panel.url(&format!("_alfakit/actions/download/{id}")))
}

/// `GET _alfakit/actions/download/{id}`: the file, once, to the user who ran the action.
pub(super) async fn download(user: PanelUser, id: String) -> laravel::Result<Response> {
    let key = format!("alfakit-download:{id}");
    let stored: Value = laravel::cache::get(&key).await?.or_abort(404)?;

    if stored["owner"] != user.key {
        return Err(laravel::abort(403));
    }

    laravel::cache::forget(&key).await?;

    let bytes: Vec<u8> = serde_json::from_value(stored["bytes"].clone()).unwrap_or_default();

    Ok(file_response(Download { name: stored["name"].as_str().unwrap_or("download").to_owned(), content_type: stored["type"].as_str().unwrap_or("application/octet-stream").to_owned(), bytes }))
}

/// The create and edit pages' form submit (`create`, `save`).
async fn page_form<U: HasPanelUser>(panel: &Arc<Panel<U>>, visit: &Visit, context: &Context, params: &Params, session: &Session, inertia: &Inertia) -> laravel::Result<Response> {
    let slug = context.resource.clone().or_abort(404)?;
    let resource = super::top_level(panel, &slug)?;
    let data = params.data.clone();
    let notifications = Notifications::new();

    let redirect = if context.page == "create" {
        let scope = scope_for(panel, visit).with_operation(Operation::Create).with_state(data.clone());

        authorize(resource.as_ref(), Ability::Create, &scope).await?;

        let form = resource.form(&scope);
        form.load_options(resource.source().as_ref(), &scope).await?;
        let values = match form.validated(&data, &scope).await? {
            Ok(values) => values,
            Err(errors) => return Ok(back_with_errors(session, inertia, errors)),
        };
        let key = match resource.source().create(values).await {
            Ok(Value::String(text)) => text,
            Ok(other) => other.to_string(),
            Err(error) if crate::actions::is_constraint_violation(&error) => return Ok(refused_by_database(inertia, &scope, &params.action, error)),
            Err(error) => return Err(error),
        };

        notifications.send(crate::notifications::Notification::make().success().title(scope.t("forms.actions.created")));
        Some(edit_url(panel, resource.as_ref(), &key))
    } else {
        let key = context.record.clone().or_abort(400)?;
        let record = resource.source().find(key.clone(), Vec::new()).await?.or_abort(404)?;
        let scope = scope_for(panel, visit).with_operation(Operation::Edit).with_record(record).with_state(data.clone());

        authorize(resource.as_ref(), Ability::Update, &scope).await?;

        let form = resource.form(&scope);
        form.load_options(resource.source().as_ref(), &scope).await?;
        let values = match form.validated(&data, &scope).await? {
            Ok(values) => values,
            Err(errors) => return Ok(back_with_errors(session, inertia, errors)),
        };

        match resource.source().update(key, values).await {
            Ok(_) => {}
            Err(error) if crate::actions::is_constraint_violation(&error) => return Ok(refused_by_database(inertia, &scope, &params.action, error)),
            Err(error) => return Err(error),
        }
        notifications.send(crate::notifications::Notification::make().success().title(scope.t("forms.actions.saved")));
        None
    };

    notifications.flash(inertia);
    inertia.flash("alfakitAction", json!({ "name": params.action, "status": "success", "closeModal": true }));

    Ok(match redirect {
        Some(url) => Redirect::to(url).into_response(),
        None => inertia.back().into_response(),
    })
}

/// A page form's create or save the database refused (a duplicate unique value, a `NOT NULL`
/// column left empty…): a danger toast and back to the form with its values, instead of a
/// server error. The error is still reported (logged).
pub(super) fn refused_by_database(inertia: &Inertia, scope: &crate::scope::Scope, action: &str, error: laravel::Error) -> Response {
    laravel::report(error);
    let notifications = Notifications::new();

    notifications.send(crate::actions::constraint_failure(scope, false));
    notifications.flash(inertia);
    inertia.flash("alfakitAction", json!({ "name": action, "status": "halted", "closeModal": false }));

    inertia.back().into_response()
}

pub(super) fn back_with_errors(session: &Session, inertia: &Inertia, errors: Map<String, Value>) -> Response {
    session.flash(ERRORS_KEY, Value::Object(errors));

    inertia.back().into_response()
}

/// The action a modal request names and its context, once the user may open its modal.
async fn openable<U: HasPanelUser>(panel: &Arc<Panel<U>>, visit: &Visit, session: &Session, params: &Params) -> laravel::Result<(Located, ActionContext)> {
    let context = Context::open(params.token.as_deref(), &panel.id, &super::user_key(visit)).map_err(rejected)?;
    let located = locate(panel, visit, session, &context, params).await?;
    let action = located.chain.last().or_abort(404)?;
    let mut arguments = action.arguments.clone();
    arguments.extend(params.arguments.clone());
    let action_context = located.context.clone().with_arguments(arguments);

    // Shown-but-unauthorised actions never open, nor do actions inside one that can't.
    let action_context = action.context_for(&action_context);
    if !action.is_visible(&action_context)
        || !action.is_authorized(&action_context)
        || !actions::ancestors_allow(&located.chain, &action_context)
        || !actions::abilities_allow(&located.chain, &action_context).await
    {
        return Err(laravel::abort(403));
    }

    Ok((located, action_context))
}

/// The modal form of the action a schema request names (`schema/refresh`, `schema/options`),
/// after the checks opening its modal makes (PHP's `ResolvesSchemas`): the action and the
/// context its form is built in.
pub(super) async fn modal_form<U: HasPanelUser>(panel: &Arc<Panel<U>>, visit: &Visit, session: &Session, params: &Params) -> laravel::Result<(Action, ActionContext)> {
    let (located, context) = openable(panel, visit, session, params).await?;
    let action = located.chain.last().or_abort(404)?.clone();

    if action.is_disabled(&context) {
        return Err(laravel::abort(403));
    }

    Ok((action, context))
}

/// `GET|POST _alfakit/actions/modal`: the modal of an action.
pub(super) async fn modal<U: HasPanelUser>(panel: &Arc<Panel<U>>, visit: &Visit, session: Session, params: Params) -> laravel::Result<Response> {
    let (located, action_context) = openable(panel, visit, &session, &params).await?;

    let notifications = Notifications::new();
    let response = actions::modal_schema(&located.chain, &action_context, Some(&session), &notifications).await?;

    Ok(Json(response.into_json()).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        let mut headers = HeaderMap::new();

        for (name, value) in pairs {
            headers.insert(*name, value.parse().unwrap());
        }

        headers
    }

    #[test]
    fn the_request_origin_and_host_come_from_the_host_header_or_a_trusted_proxy() {
        assert_eq!(request_origin(&headers(&[("host", "app.test:8091")])), "http://app.test:8091");
        assert_eq!(request_origin(&headers(&[("host", "app.test"), ("x-forwarded-proto", "https, http"), ("x-forwarded-host", "shop.test")])), "https://shop.test");
        assert_eq!(request_origin(&headers(&[("host", "app.test"), ("x-forwarded-proto", "javascript")])), "http://app.test");
        assert_eq!(request_origin(&HeaderMap::new()), "http://localhost");

        assert_eq!(host_of("http://app.test:8091"), "app.test");
        assert_eq!(host_of("https://[::1]:443"), "[::1]");
        assert_eq!(host_of("http://[::1]"), "[::1]");
        assert_eq!(host_of("http://app.test"), "app.test");
    }

    #[test]
    fn an_inertia_visit_off_the_origin_is_a_full_page_load() {
        let inertia = headers(&[("host", "app.test:8091"), ("x-inertia", "true")]);
        let plain = headers(&[("host", "app.test:8091")]);

        assert!(needs_full_page_load(&inertia, "https://checkout.example/pay"));
        assert!(needs_full_page_load(&inertia, "http://app.test/admin"));
        assert!(!needs_full_page_load(&inertia, "http://app.test:8091/admin"));
        assert!(!needs_full_page_load(&inertia, "/admin/posts"));
        assert!(!needs_full_page_load(&plain, "https://checkout.example/pay"));
    }
}
