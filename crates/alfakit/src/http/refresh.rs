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
//! Both act on the form the context token and `component` name, as PHP's `ResolvesSchemas`
//! does, and authorise like the page or modal that shows it:
//!
//! - `form`: the create or edit page's form (of a resource or a nested resource), or the
//!   dashboard's filters form;
//! - `action:<owner>.<path>`: an action's modal form (`action:table.edit`,
//!   `action:relationManager:tags.attach`, `action:create`), found the way running the action
//!   finds it, with the request's record and selection; on the dashboard, `action:filter` is
//!   the filters slide-over;
//! - `table.filters`, `relationManager:<name>.filters`: a table's filters form (options
//!   endpoint only), as the table that shows it is authorised.

use std::collections::HashMap;
use std::sync::Arc;

use laravel::axum::Extension;
use laravel::axum::extract::Query as RawQuery;
use laravel::axum::extract::RawQuery as QueryString;
use laravel::http::{IntoResponse, Json, Response};
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use super::{actions, authorize, dashboard, nested, rejected, scope_for};
use crate::forms::{Form, OptionsQuery, OptionsSearch, StateUpdate, state};
use crate::panel::{HasPanelUser, Panel, Visit};
use crate::resource::Ability;
use crate::scope::{Operation, Scope};
use crate::source::DataSource;
use crate::token::Context;

/// Registers the schema endpoints in the panel's route group.
pub(super) fn routes<U: HasPanelUser>(route: &mut Router, panel: &Arc<Panel<U>>) {
    let p = panel.clone();
    route.post("/_alfakit/schema/refresh", move |Extension(visit): Extension<Visit>, session: Session, Json(body): Json<Value>| {
        let p = p.clone();
        async move { refresh(&p, &visit, &session, body).await }
    });

    let p = panel.clone();
    route.get("/_alfakit/schema/options", move |Extension(visit): Extension<Visit>, session: Session, RawQuery(query): RawQuery<HashMap<String, String>>, QueryString(raw): QueryString| {
        let p = p.clone();
        async move { options(&p, &visit, &session, query, super::query::parse(raw.as_deref().unwrap_or_default())).await }
    });
}

type BuildForm = Box<dyn Fn(&Scope) -> Arc<Form> + Send + Sync>;

/// The form a schema request names: the scope it is built in (operation, record, user,
/// without the browser's state), how to build it for a state, and the data source its
/// relationship fields read.
struct Target {
    scope: Scope,
    form: BuildForm,
    source: Option<Arc<dyn DataSource>>,
}

impl Target {
    async fn load_options(&self, form: &Form, scope: &Scope) -> laravel::Result<()> {
        match &self.source {
            Some(source) => form.load_options(source.as_ref(), scope).await,
            None => Ok(()),
        }
    }
}

/// Finds the form a request's token and `component` name, after the checks of the page or
/// modal that shows it.
async fn target<U: HasPanelUser>(panel: &Arc<Panel<U>>, visit: &Visit, session: &Session, request: &Value) -> laravel::Result<Target> {
    let context = Context::open(request["token"].as_str(), &panel.id, &super::user_key(visit)).map_err(rejected)?;
    let component = request["component"].as_str().filter(|component| !component.is_empty()).unwrap_or("form");

    if context.page == dashboard::PAGE {
        return match component {
            "form" | "action:filter" => dashboard_filters(panel, visit),
            _ => Err(laravel::abort(404)),
        };
    }

    if let Some(reference) = component.strip_prefix("action:") {
        let params = actions::Params::for_action_form(request, reference);
        let (action, context) = actions::modal_form(panel, visit, session, &params).await?;

        if !action.has_form(&context) {
            return Err(laravel::abort(404));
        }

        let source = context.owner.as_ref().map(|owner| owner.source.clone());
        let scope = context.scope.clone();
        let form: BuildForm = Box::new(move |scope: &Scope| {
            let mut context = context.clone();
            context.scope = scope.clone();
            action.resolve_form(&context).unwrap_or_else(|| Arc::new(Form::new()))
        });

        return Ok(Target { scope, form, source });
    }

    if component != "form" {
        return Err(laravel::abort(404));
    }

    if context.parent.is_some() {
        return nested_form(panel, visit, &context).await;
    }

    let resource = super::top_level(panel, context.resource.as_deref().or_abort(404)?)?;
    let mut scope = scope_for(panel, visit);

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

    let source = Some(resource.source());

    Ok(Target { scope, form: Box::new(move |scope: &Scope| Arc::new(resource.form(scope))), source })
}

/// The create or edit page form of a nested resource.
async fn nested_form<U: HasPanelUser>(panel: &Arc<Panel<U>>, visit: &Visit, context: &Context) -> laravel::Result<Target> {
    let nested = nested::from_context(panel, context, visit).await?;
    let mut scope = scope_for(panel, visit);

    match context.page.as_str() {
        "create" => {
            scope = scope.with_operation(Operation::Create);
            authorize(nested.resource.as_ref(), Ability::Create, &scope).await?;
        }
        "edit" => {
            let key = context.record.clone().or_abort(400)?;
            let record = nested.source.find(key, Vec::new()).await?.or_abort(404)?;
            scope = scope.with_operation(Operation::Edit).with_record(record);
            authorize(nested.resource.as_ref(), Ability::Update, &scope).await?;
        }
        _ => return Err(laravel::abort(404)),
    }

    let resource = nested.resource.clone();

    Ok(Target { scope, form: Box::new(move |scope: &Scope| Arc::new(resource.form(scope))), source: Some(nested.source.clone()) })
}

/// The dashboard's filters form (inline, or in the filter action's slide-over).
fn dashboard_filters<U: HasPanelUser>(panel: &Arc<Panel<U>>, visit: &Visit) -> laravel::Result<Target> {
    let board = panel.dashboard.clone().or_abort(404)?;
    let scope = scope_for(panel, visit).with_operation(Operation::Create);

    board.filters_form_for(&scope).or_abort(404)?;

    let form: BuildForm = Box::new(move |scope: &Scope| Arc::new(board.filters_form_for(scope).map(|(_, form)| form).unwrap_or_else(Form::new)));

    Ok(Target { scope, form, source: None })
}

/// Builds the form for the sent state: fields the browser doesn't have yet (just shown) start
/// from the server's value, read-only and disabled fields keep it.
async fn build(target: &Target, sent: Map<String, Value>) -> laravel::Result<(Scope, Arc<Form>)> {
    let draft = target.scope.clone().with_state(sent.clone());
    let form = (target.form)(&draft);
    target.load_options(&form, &draft).await?;

    let server = form.server_state(&draft);
    let mut current = sent;

    for (path, field) in form.fields_at(&draft) {
        let keep_server = field.is_read_only(&draft) || field.is_disabled(&draft) || state::get_path(&current, &path).is_none();

        if keep_server {
            state::set_path(&mut current, &path, state::get_path(&server, &path).cloned().unwrap_or(Value::Null));
        }
    }

    let scope = target.scope.clone().with_state(current);
    let form = (target.form)(&scope);
    target.load_options(&form, &scope).await?;

    Ok((scope, form))
}

async fn refresh<U: HasPanelUser>(panel: &Arc<Panel<U>>, visit: &Visit, session: &Session, body: Value) -> laravel::Result<Response> {
    let target = target(panel, visit, session, &body).await?;
    let sent = body["state"].as_object().cloned().unwrap_or_default();
    let (scope, form) = build(&target, sent).await?;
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
    let (scope, form) = build(&target, current).await?;

    Ok(Json(form.payload(&scope)).into_response())
}

async fn options<U: HasPanelUser>(panel: &Arc<Panel<U>>, visit: &Visit, session: &Session, query: HashMap<String, String>, request: Value) -> laravel::Result<Response> {
    if let Some(owner) = request["component"].as_str().and_then(|component| component.strip_suffix(".filters")) {
        return filter_options(panel, visit, session, &query, &request, owner).await;
    }

    let target = target(panel, visit, session, &request).await?;
    let sent = query.get("state").and_then(|text| serde_json::from_str::<Value>(text).ok()).and_then(|value| value.as_object().cloned()).unwrap_or_default();
    let (scope, form) = build(&target, sent).await?;
    let path = query.get("path").cloned().unwrap_or_default();
    let field = form.fields_at(&scope).into_iter().find(|(at, _)| *at == path).map(|(_, field)| field).or_abort(404)?;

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
            let source = target.source.as_ref().or_abort(404)?;

            source.options(&name, search, limit).await?.into_iter().map(|(value, label)| (crate::forms::options::value_key(&value), label)).collect()
        }
    };

    let options: Vec<Value> = results.into_iter().map(|(value, label)| json!({ "value": value, "label": label })).collect();

    Ok(Json(json!({ "options": options })).into_response())
}

/// `schema/options` for a searchable select of a table's filters form (`table.filters`, on a
/// list page or a nested resource's list page, or `relationManager:<name>.filters`).
async fn filter_options<U: HasPanelUser>(panel: &Arc<Panel<U>>, visit: &Visit, session: &Session, query: &HashMap<String, String>, request: &Value, owner: &str) -> laravel::Result<Response> {
    let context = Context::open(request["token"].as_str(), &panel.id, &super::user_key(visit)).map_err(rejected)?;

    let (table, source, scope) = if owner == "table" {
        if context.parent.is_some() {
            if context.page != "list" {
                return Err(laravel::abort(404));
            }

            let nested = nested::from_context(panel, &context, visit).await?;
            let scope = scope_for(panel, visit);
            authorize(nested.resource.as_ref(), Ability::ViewAny, &scope).await?;

            (nested.resource.table(&scope), nested.source.clone(), scope)
        } else {
            if context.page != "list" {
                return Err(laravel::abort(404));
            }

            let resource = super::top_level(panel, context.resource.as_deref().or_abort(404)?)?;
            let scope = scope_for(panel, visit);
            authorize(resource.as_ref(), Ability::ViewAny, &scope).await?;
            let user = super::signed_in(visit);

            (super::tables::table_for(panel, &resource, &scope, session, &user), resource.source(), scope)
        }
    } else if owner.starts_with(super::relation_managers::PREFIX) {
        let located = super::relation_managers::locate(panel, &context, visit, owner).await?;

        (located.table, located.related, located.scope)
    } else {
        return Err(laravel::abort(404));
    };

    let path = query.get("path").cloned().unwrap_or_default();
    let mut values: Vec<(usize, Value)> = query
        .iter()
        .filter_map(|(key, value)| {
            let index = key.strip_prefix("values[")?.strip_suffix(']')?.parse::<usize>().ok()?;
            Some((index, json!(value)))
        })
        .collect();
    values.sort_by_key(|(index, _)| *index);
    let values: Vec<Value> = values.into_iter().map(|(_, value)| value).collect();
    let wants_labels = !values.is_empty() || query.contains_key("values");
    let search = query.get("search").map(String::as_str).unwrap_or_default();

    let answer = table.filter_options(&scope, source.as_ref(), &path, search, wants_labels.then_some(values.as_slice())).await?.or_abort(404)?;

    Ok(Json(answer).into_response())
}
