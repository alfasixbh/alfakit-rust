//! The panel's routes: the list, create, view and edit pages of every resource, and the
//! internal endpoints the renderers call (`_alfakit/actions`, `_alfakit/actions/modal`,
//! `_alfakit/schema/validate`).

mod inertia;

use std::collections::HashMap;
use std::sync::Arc;

use laravel::auth::{Auth, Authenticate};
use laravel::axum::extract::Query as RawQuery;
use laravel::http::{IntoResponse, Json, Redirect, Response, StatusCode};
use laravel::inertia::Inertia;
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::actions::{Action, ActionCall, ActionOutcome, create_action, delete_action, edit_action};
use crate::panel::{HasPanelUser, Panel};
use crate::record::Record;
use crate::resource::{Ability, Resource};
use crate::scope::{Operation, PanelUser, Scope};
use crate::support::headline;
use crate::tables::TableState;
use crate::token::Context;

const COMPONENT: &str = "Alfakit/Page";

impl<U: HasPanelUser> Panel<U> {
    /// Registers the panel's pages and internal endpoints, for signed-in users, with the
    /// panel's own Inertia middleware (root view and shared props).
    pub fn routes(self, route: &mut Router) {
        let panel = Arc::new(self);
        let prefix = format!("/{}", panel.path);
        let middleware = inertia::PanelInertia { root_view: panel.root_view.clone() };

        route.prefix(&prefix).middleware(Authenticate).middleware(laravel::inertia::middleware(middleware)).group(|route| {
            let p = panel.clone();
            route.get("/", move || {
                let p = p.clone();
                async move { dashboard(&p) }
            });

            let p = panel.clone();
            route.post("/logout", move |auth: Auth<U>| {
                let p = p.clone();
                async move { logout(&p, auth).await }
            });

            let p = panel.clone();
            route.post("/_alfakit/actions", move |Authenticated(user): Authenticated<U>, session: Session, inertia: Inertia, Json(body): Json<Value>| {
                let p = p.clone();
                async move { action(&p, user.panel_user(), session, inertia, body).await }
            });

            let p = panel.clone();
            route.get("/_alfakit/actions/modal", move |Authenticated(user): Authenticated<U>, RawQuery(query): RawQuery<HashMap<String, String>>| {
                let p = p.clone();
                async move { modal(&p, user.panel_user(), query).await }
            });

            let p = panel.clone();
            route.post("/_alfakit/schema/validate", move |Authenticated(user): Authenticated<U>, Json(body): Json<Value>| {
                let p = p.clone();
                async move { validate_step(&p, user.panel_user(), body).await }
            });

            let p = panel.clone();
            route.get("/{resource}", move |Authenticated(user): Authenticated<U>, session: Session, Params(slug): Params<String>, RawQuery(query): RawQuery<HashMap<String, String>>| {
                let p = p.clone();
                async move { list(&p, session, user.panel_user(), &slug, query).await }
            });

            let p = panel.clone();
            route.get("/{resource}/create", move |Authenticated(user): Authenticated<U>, session: Session, Params(slug): Params<String>| {
                let p = p.clone();
                async move { create(&p, session, user.panel_user(), &slug).await }
            });

            let p = panel.clone();
            route.get("/{resource}/{record}", move |Authenticated(user): Authenticated<U>, session: Session, Params((slug, record)): Params<(String, String)>| {
                let p = p.clone();
                async move { view(&p, session, user.panel_user(), &slug, record).await }
            });

            let p = panel.clone();
            route.get("/{resource}/{record}/edit", move |Authenticated(user): Authenticated<U>, session: Session, Params((slug, record)): Params<(String, String)>| {
                let p = p.clone();
                async move { edit(&p, session, user.panel_user(), &slug, record).await }
            });
        });
    }
}

// ---------------------------------------------------------------- pages

fn dashboard<U: HasPanelUser>(panel: &Panel<U>) -> Response {
    let first = panel.resources.first().map(|resource| resource.slug().to_owned()).unwrap_or_default();

    Redirect::to(panel.url(&first)).into_response()
}

fn scope_for<U: HasPanelUser>(panel: &Panel<U>, user: PanelUser) -> Scope {
    Scope::new(panel.id.as_str(), user)
}

async fn authorize(resource: &dyn Resource, ability: Ability, scope: &Scope) -> laravel::Result<()> {
    if resource.can(ability, scope).await { Ok(()) } else { Err(laravel::abort(403)) }
}

fn record_title(resource: &dyn Resource, record: &Record) -> String {
    resource
        .record_title_attribute()
        .and_then(|attribute| record.text(attribute))
        .unwrap_or_else(|| record.key_string())
}

fn edit_url<U: HasPanelUser>(panel: &Panel<U>, resource: &dyn Resource, key: &str) -> String {
    panel.url(&format!("{}/{key}/edit", resource.slug()))
}

/// The table's row actions: the resource's own, or View (with an infolist), Edit and Delete.
fn row_actions<U: HasPanelUser>(panel: &Arc<Panel<U>>, resource: &Arc<dyn Resource>, table: &crate::tables::Table, scope: &Scope) -> Vec<Action> {
    if !table.record_actions.is_empty() {
        return table.record_actions.clone();
    }

    let base = panel.url(resource.slug());
    let mut actions = Vec::new();

    if resource.infolist(scope).is_some() {
        let base = base.clone();
        actions.push(view_action(move |record| format!("{base}/{}", record.key_string())));
    }

    actions.push(edit_action(move |record| format!("{base}/{}/edit", record.key_string())));
    actions.push(delete_action());
    actions
}

/// Opens a record's view page (PHP's `ViewAction`).
fn view_action(url: impl Fn(&Record) -> String + Send + Sync + 'static) -> Action {
    Action::make("view").label("View").icon("eye").color("gray").record_url(move |record| record.map(&url))
}

async fn list<U: HasPanelUser>(panel: &Arc<Panel<U>>, session: Session, user: PanelUser, slug: &str, query: HashMap<String, String>) -> laravel::Result<Response> {
    let resource = panel.find(slug).or_abort(404)?.clone();
    let scope = scope_for(panel, user.clone());

    authorize(resource.as_ref(), Ability::ViewAny, &scope).await?;

    let mut table = resource.table(&scope);
    table.record_actions = row_actions(panel, &resource, &table, &scope);

    let state = TableState::from_query(&query);
    let list_query = table.query(&state);
    let page = resource.source().list(list_query.clone()).await?;
    let plural = resource.plural_model_label().to_owned();
    let list_url = panel.url(slug);
    let block = table.block(&scope, &state, &page, &list_query, resource.model_label(), &plural, |record| {
        Some(edit_url(panel, resource.as_ref(), &record.key_string()))
    });

    let header_actions = if table.header_actions.is_empty() && resource.can(Ability::Create, &scope).await {
        vec![create_action(resource.model_label(), panel.url(&format!("{slug}/create")))]
    } else {
        table.header_actions.clone()
    };

    let title = headline(&plural);
    let token = Context::new(&panel.id, Some(slug), "list", None, user.key.clone()).seal()?;
    let page = json!({
        "class": format!("{slug}/list"),
        "layout": "app",
        "title": title,
        "heading": title,
        "breadcrumbs": [{ "label": title, "url": list_url }, { "label": "List" }],
        "headerActions": header_actions.iter().map(|action| action.schema_for(None, &scope)).collect::<Vec<_>>(),
        "content": [block],
        "token": token,
    });

    render(panel, &session, &user, &request_url(&list_url, &query), page)
}

async fn create<U: HasPanelUser>(panel: &Arc<Panel<U>>, session: Session, user: PanelUser, slug: &str) -> laravel::Result<Response> {
    let resource = panel.find(slug).or_abort(404)?.clone();
    let scope = scope_for(panel, user.clone()).with_operation(Operation::Create);

    authorize(resource.as_ref(), Ability::Create, &scope).await?;

    let form = resource.form(&scope);
    let state = form.default_state(&scope);
    let title = format!("Create {}", resource.model_label());
    let list_url = panel.url(slug);
    let actions = form_actions("create", "Create", &list_url);

    let page = json!({
        "class": format!("{slug}/create"),
        "layout": "app",
        "title": title,
        "heading": title,
        "breadcrumbs": [{ "label": headline(resource.plural_model_label()), "url": list_url }, { "label": "Create" }],
        "content": [form.block(&scope, "create", state, actions)],
        "token": Context::new(&panel.id, Some(slug), "create", None, user.key.clone()).seal()?,
    });

    render(panel, &session, &user, &panel.url(&format!("{slug}/create")), page)
}

async fn edit<U: HasPanelUser>(panel: &Arc<Panel<U>>, session: Session, user: PanelUser, slug: &str, key: String) -> laravel::Result<Response> {
    let resource = panel.find(slug).or_abort(404)?.clone();
    let record = resource.source().find(json!(key), Vec::new()).await?.or_abort(404)?;
    let scope = scope_for(panel, user.clone()).with_operation(Operation::Edit).with_record(record.clone());

    authorize(resource.as_ref(), Ability::Update, &scope).await?;

    let form = resource.form(&scope);
    let state = form.state_of(&record, &scope);
    let name = record_title(resource.as_ref(), &record);
    let title = format!("Edit {name}");
    let list_url = panel.url(slug);
    let actions = form_actions("save", "Save changes", &list_url);
    let view_scope = scope.clone().with_operation(Operation::View);
    let header_actions: Vec<Value> = if resource.infolist(&view_scope).is_some() && resource.can(Ability::View, &view_scope).await {
        let url = panel.url(&format!("{slug}/{key}"));
        vec![view_action(move |_| url.clone()).schema_for(Some(&record), &scope)]
    } else {
        Vec::new()
    };

    let page = json!({
        "class": format!("{slug}/edit"),
        "headerActions": header_actions,
        "layout": "app",
        "title": title,
        "heading": title,
        "breadcrumbs": [{ "label": headline(resource.plural_model_label()), "url": list_url }, { "label": name }, { "label": "Edit" }],
        "content": [form.block(&scope, "edit", state, actions)],
        "token": Context::new(&panel.id, Some(slug), "edit", Some(record.key.clone()), user.key.clone()).seal()?,
        "record": record.key,
    });

    render(panel, &session, &user, &edit_url(panel, resource.as_ref(), &key), page)
}

async fn view<U: HasPanelUser>(panel: &Arc<Panel<U>>, session: Session, user: PanelUser, slug: &str, key: String) -> laravel::Result<Response> {
    let resource = panel.find(slug).or_abort(404)?.clone();
    let bare = scope_for(panel, user.clone()).with_operation(Operation::View);
    // The relationships the entries read (`category.name`) are loaded with the record.
    let with = resource.infolist(&bare).or_abort(404)?.relations(&bare);
    let record = resource.source().find(json!(key), with).await?.or_abort(404)?;
    let scope = bare.with_record(record.clone());

    authorize(resource.as_ref(), Ability::View, &scope).await?;

    let infolist = resource.infolist(&scope).or_abort(404)?;
    let name = record_title(resource.as_ref(), &record);
    let list_url = panel.url(slug);
    let mut header_actions = Vec::new();

    if resource.can(Ability::Update, &scope).await {
        let url = edit_url(panel, resource.as_ref(), &key);
        header_actions.push(edit_action(move |_| url.clone()).schema_for(Some(&record), &scope));
    }

    let page = json!({
        "class": format!("{slug}/view"),
        "layout": "app",
        "title": name,
        "heading": name,
        "breadcrumbs": [{ "label": headline(resource.plural_model_label()), "url": list_url }, { "label": name }],
        "headerActions": header_actions,
        "content": [infolist.block(&scope)],
        "token": Context::new(&panel.id, Some(slug), "view", Some(record.key.clone()), user.key.clone()).seal()?,
        "record": record.key,
    });

    render(panel, &session, &user, &panel.url(&format!("{slug}/{key}")), page)
}

fn form_actions(action: &str, label: &str, cancel_url: &str) -> Vec<Value> {
    vec![
        json!({ "type": "Action", "name": action, "label": label, "color": "primary", "variant": "button", "hasAction": true, "keyBindings": ["mod+s"] }),
        json!({ "type": "Action", "name": "cancel", "label": "Cancel", "color": "gray", "variant": "button", "url": cancel_url }),
    ]
}

fn render<U: HasPanelUser>(panel: &Panel<U>, session: &Session, user: &PanelUser, url: &str, page: Value) -> laravel::Result<Response> {
    let errors = session.get::<Value>(ERRORS_KEY).filter(Value::is_object).unwrap_or_else(|| json!({}));

    Ok(laravel::inertia::render(
        COMPONENT,
        json!({
            "errors": errors,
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

    let encoded: Vec<String> = pairs.iter().map(|(key, value)| format!("{}={}", encode(key), encode(value))).collect();

    format!("{path}?{}", encoded.join("&"))
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

// ---------------------------------------------------------------- internal endpoints

fn rejected(rejection: crate::token::Rejection) -> laravel::Error {
    laravel::abort(rejection.status())
}

/// `POST _alfakit/actions`: runs a form or row action, as an Inertia visit.
async fn action<U: HasPanelUser>(panel: &Arc<Panel<U>>, user: PanelUser, session: Session, inertia: Inertia, body: Value) -> laravel::Result<Response> {
    let context = Context::open(body["token"].as_str(), &panel.id, &user.key).map_err(rejected)?;
    let slug = context.resource.clone().or_abort(404)?;
    let resource = panel.find(&slug).or_abort(404)?.clone();
    let name = body["action"].as_str().unwrap_or_default().to_owned();
    let data = body["data"].as_object().cloned().unwrap_or_default();

    let outcome = match (context.page.as_str(), name.as_str()) {
        ("create", "create") => {
            let scope = scope_for(panel, user.clone()).with_operation(Operation::Create).with_state(data.clone());

            authorize(resource.as_ref(), Ability::Create, &scope).await?;

            let values = match resource.form(&scope).validated(&data, &scope).await? {
                Ok(values) => values,
                Err(errors) => return Ok(back_with_errors(&session, &inertia, errors)),
            };
            let key = resource.source().create(values).await?;
            let key = match key {
                Value::String(text) => text,
                other => other.to_string(),
            };

            ActionOutcome::notify("Created").redirect(edit_url(panel, resource.as_ref(), &key))
        }
        ("edit", "save") => {
            let key = context.record.clone().or_abort(400)?;
            let record = resource.source().find(key.clone(), Vec::new()).await?.or_abort(404)?;
            let scope = scope_for(panel, user.clone()).with_operation(Operation::Edit).with_record(record).with_state(data.clone());

            authorize(resource.as_ref(), Ability::Update, &scope).await?;

            let values = match resource.form(&scope).validated(&data, &scope).await? {
                Ok(values) => values,
                Err(errors) => return Ok(back_with_errors(&session, &inertia, errors)),
            };

            resource.source().update(key, values).await?;

            ActionOutcome::notify("Saved")
        }
        ("list", _) => {
            // A row action names its record; the token only says which list it came from.
            let key = body.get("record").cloned().filter(|key| !key.is_null()).or_abort(400)?;
            let record = resource.source().find(key, Vec::new()).await?.or_abort(404)?;
            let scope = scope_for(panel, user.clone()).with_record(record.clone());
            let mut table = resource.table(&scope);
            table.record_actions = row_actions(panel, &resource, &table, &scope);
            let action = table.record_actions.into_iter().find(|action| action.name() == name).or_abort(404)?;

            if !action.is_visible_for(Some(&record), &scope) {
                return Err(laravel::abort(403));
            }

            if action.name() == "delete" {
                authorize(resource.as_ref(), Ability::Delete, &scope).await?;
            }

            let handler = action.handler().or_abort(404)?.clone();

            handler(ActionCall { scope, record: Some(record), data, source: resource.source() }).await?
        }
        _ => return Err(laravel::abort(404)),
    };

    notify(&inertia, &name, &outcome);

    Ok(match outcome.redirect {
        Some(url) => Redirect::to(url).into_response(),
        None => inertia.back().into_response(),
    })
}

/// The session key the panel keeps a form's errors under for the next page. The panel's routes
/// run inside the application's own Inertia middleware too, which would take Inertia's error
/// bags first, so the panel hands its errors over itself and sends them in the page's props.
const ERRORS_KEY: &str = "alfakit.errors";

fn back_with_errors(session: &Session, inertia: &Inertia, errors: Map<String, Value>) -> Response {
    session.flash(ERRORS_KEY, Value::Object(errors));

    inertia.back().into_response()
}

/// The toast and the action result the next page carries in its `flash`.
fn notify(inertia: &Inertia, action: &str, outcome: &ActionOutcome) {
    if let Some(title) = &outcome.notification {
        let id = format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|time| time.as_nanos()).unwrap_or_default());

        inertia.flash(
            "alfakitNotifications",
            json!([{ "id": id, "title": title, "status": "success", "icon": "circle-check", "iconColor": "success", "duration": 6000, "format": "alfakit" }]),
        );
    }

    inertia.flash("alfakitAction", json!({ "name": action, "status": "success", "closeModal": true }));
}

/// `GET _alfakit/actions/modal`: the modal of a row action.
async fn modal<U: HasPanelUser>(panel: &Arc<Panel<U>>, user: PanelUser, query: HashMap<String, String>) -> laravel::Result<Response> {
    let context = Context::open(query.get("token").map(String::as_str), &panel.id, &user.key).map_err(rejected)?;
    let resource = panel.find(context.resource.as_deref().unwrap_or_default()).or_abort(404)?.clone();
    let key = query.get("record").cloned().or_abort(400)?;
    let record = resource.source().find(json!(key), Vec::new()).await?.or_abort(404)?;
    let scope = scope_for(panel, user).with_record(record.clone());
    let mut table = resource.table(&scope);
    table.record_actions = row_actions(panel, &resource, &table, &scope);
    let name = query.get("action").cloned().unwrap_or_default();
    let action = table.record_actions.iter().find(|action| action.name() == name && action.modal_options().is_some()).or_abort(404)?;

    if context.page != "list" || !action.is_visible_for(Some(&record), &scope) {
        return Err(laravel::abort(404));
    }

    Ok(Json(action.modal_schema(Some(&record), Some(record_title(resource.as_ref(), &record)))).into_response())
}

/// `POST _alfakit/schema/validate`: validates the fields of one wizard step (`step` is the
/// Step's key) with the browser's state. Answers 204, or 422 with that step's errors.
async fn validate_step<U: HasPanelUser>(panel: &Arc<Panel<U>>, user: PanelUser, body: Value) -> laravel::Result<Response> {
    let context = Context::open(body["token"].as_str(), &panel.id, &user.key).map_err(rejected)?;
    let resource = panel.find(context.resource.as_deref().unwrap_or_default()).or_abort(404)?.clone();
    let state = body["state"].as_object().cloned().unwrap_or_default();
    let step = body["step"].as_str().unwrap_or_default().to_owned();

    let scope = match context.page.as_str() {
        "create" => {
            let scope = scope_for(panel, user).with_operation(Operation::Create).with_state(state.clone());
            authorize(resource.as_ref(), Ability::Create, &scope).await?;
            scope
        }
        "edit" => {
            let key = context.record.clone().or_abort(400)?;
            let record = resource.source().find(key, Vec::new()).await?.or_abort(404)?;
            let scope = scope_for(panel, user).with_operation(Operation::Edit).with_record(record).with_state(state.clone());
            authorize(resource.as_ref(), Ability::Update, &scope).await?;
            scope
        }
        _ => return Err(laravel::abort(404)),
    };

    let form = resource.form(&scope);
    let schemas = crate::component::schemas(&form.components, &scope);
    let paths = step_state_paths(&schemas, &step).or_abort(404)?;
    let rules = crate::component::fields(&form.components, &scope)
        .into_iter()
        .filter(|field| paths.iter().any(|path| path == field.state_path()))
        .map(|field| (field.state_path().to_owned(), field.rules(&scope)))
        .collect();

    match crate::validation::validate(&state, rules).await? {
        Ok(()) => Ok(StatusCode::NO_CONTENT.into_response()),
        Err(errors) => {
            let errors: Map<String, Value> = errors.into_iter().map(|(path, message)| (path, json!([message]))).collect();
            let message = errors.values().next().and_then(|messages| messages[0].as_str()).unwrap_or("The given data was invalid.").to_owned();

            Ok((StatusCode::UNPROCESSABLE_ENTITY, Json(json!({ "message": message, "errors": errors }))).into_response())
        }
    }
}

/// The state paths of the fields inside the `Step` with this key, in a rendered schema.
fn step_state_paths(schemas: &[Value], step: &str) -> Option<Vec<String>> {
    fn collect(node: &Value, paths: &mut Vec<String>) {
        if let Some(path) = node.get("statePath").and_then(Value::as_str) {
            paths.push(path.to_owned());
        }

        for child in node.get("schema").and_then(Value::as_array).into_iter().flatten() {
            collect(child, paths);
        }
    }

    for node in schemas {
        if node.get("type").and_then(Value::as_str) == Some("Step") && node.get("key").and_then(Value::as_str) == Some(step) {
            let mut paths = Vec::new();
            collect(node, &mut paths);
            return Some(paths);
        }

        if let Some(found) = node.get("schema").and_then(Value::as_array).and_then(|children| step_state_paths(children, step)) {
            return Some(found);
        }
    }

    None
}

async fn logout<U: HasPanelUser>(panel: &Panel<U>, auth: Auth<U>) -> laravel::Result<Response> {
    auth.logout().await?;

    let login = panel.login_url.clone().unwrap_or_else(|| panel.url("login"));

    Ok(Redirect::to(login).with_status(StatusCode::SEE_OTHER).into_response())
}
