//! The panel's routes: the list, create and edit pages of every resource, and the internal
//! endpoints the renderers call (`_alfakit/actions`, `_alfakit/actions/modal`).

mod dashboard;
mod inertia;
mod nested;
mod relation_managers;
mod tables;

use std::collections::HashMap;
use std::sync::Arc;

use laravel::auth::{Auth, Authenticate};
use laravel::axum::extract::Query as RawQuery;
use laravel::axum::extract::RawQuery as QueryString;
use laravel::axum::http::HeaderMap;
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
            route.get("/", move |Authenticated(user): Authenticated<U>, session: Session, headers: HeaderMap, RawQuery(query): RawQuery<HashMap<String, String>>| {
                let p = p.clone();
                async move {
                    match p.dashboard.clone() {
                        Some(board) => dashboard::show(&p, &board, session, user.panel_user(), &headers, query).await,
                        None => Ok(dashboard(&p)),
                    }
                }
            });

            let p = panel.clone();
            route.post("/logout", move |auth: Auth<U>| {
                let p = p.clone();
                async move { logout(&p, auth).await }
            });

            let p = panel.clone();
            route.post("/_alfakit/actions", move |Authenticated(user): Authenticated<U>, session: Session, inertia: Inertia, headers: HeaderMap, Json(body): Json<Value>| {
                let p = p.clone();
                async move { action(&p, user.panel_user(), session, inertia, headers, body).await }
            });

            let p = panel.clone();
            route.get("/_alfakit/actions/modal", move |Authenticated(user): Authenticated<U>, session: Session, RawQuery(query): RawQuery<HashMap<String, String>>| {
                let p = p.clone();
                async move { modal(&p, user.panel_user(), &session, query).await }
            });

            tables::routes(route, &panel);

            let p = panel.clone();
            route.get("/{resource}", move |Authenticated(user): Authenticated<U>, session: Session, headers: HeaderMap, Params(slug): Params<String>, RawQuery(query): RawQuery<HashMap<String, String>>, QueryString(raw): QueryString| {
                let p = p.clone();
                async move { list(&p, session, user.panel_user(), &headers, &slug, query, raw.unwrap_or_default()).await }
            });

            let p = panel.clone();
            route.get("/{resource}/create", move |Authenticated(user): Authenticated<U>, session: Session, Params(slug): Params<String>| {
                let p = p.clone();
                async move { create(&p, session, user.panel_user(), &slug).await }
            });

            // Nested resources: `/posts/{post}/comments`, `…/create`, `…/{child_record}/edit`.
            let p = panel.clone();
            route.get("/{resource}/{record}/{child}", move |Authenticated(user): Authenticated<U>, session: Session, Params(path): Params<(String, String, String)>, RawQuery(query): RawQuery<HashMap<String, String>>| {
                let p = p.clone();
                async move { nested::list(&p, session, user.panel_user(), path, query).await }
            });

            let p = panel.clone();
            route.get("/{resource}/{record}/{child}/create", move |Authenticated(user): Authenticated<U>, session: Session, Params(path): Params<(String, String, String)>| {
                let p = p.clone();
                async move { nested::create(&p, session, user.panel_user(), path).await }
            });

            let p = panel.clone();
            route.get("/{resource}/{record}/{child}/{child_record}/edit", move |Authenticated(user): Authenticated<U>, session: Session, Params(path): Params<(String, String, String, String)>| {
                let p = p.clone();
                async move { nested::edit(&p, session, user.panel_user(), path).await }
            });

            let p = panel.clone();
            route.get("/{resource}/{record}/edit", move |Authenticated(user): Authenticated<U>, session: Session, headers: HeaderMap, Params((slug, record)): Params<(String, String)>, RawQuery(query): RawQuery<HashMap<String, String>>| {
                let p = p.clone();
                async move { edit(&p, session, user.panel_user(), &headers, &slug, record, query).await }
            });
        });
    }
}

// ---------------------------------------------------------------- pages

fn dashboard<U: HasPanelUser>(panel: &Panel<U>) -> Response {
    let first = panel.resources.first().map(|resource| resource.slug().to_owned()).unwrap_or_default();

    Redirect::to(panel.url(&first)).into_response()
}

/// A resource with pages of its own (nested resources are reached through their parent).
fn top_level<U: HasPanelUser>(panel: &Panel<U>, slug: &str) -> laravel::Result<Arc<dyn Resource>> {
    panel.find(slug).filter(|resource| resource.parent().is_none()).cloned().or_abort(404)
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

/// The table's row actions: the resource's own, or Edit and Delete.
fn row_actions<U: HasPanelUser>(panel: &Arc<Panel<U>>, resource: &Arc<dyn Resource>, table: &crate::tables::Table) -> Vec<Action> {
    if !table.record_actions.is_empty() {
        return table.record_actions.clone();
    }

    let base = panel.url(resource.slug());

    vec![edit_action(move |record| format!("{base}/{}/edit", record.key_string())), delete_action()]
}

async fn list<U: HasPanelUser>(panel: &Arc<Panel<U>>, session: Session, user: PanelUser, headers: &HeaderMap, slug: &str, query: HashMap<String, String>, raw: String) -> laravel::Result<Response> {
    let resource = top_level(panel, slug)?;
    let scope = scope_for(panel, user.clone());

    authorize(resource.as_ref(), Ability::ViewAny, &scope).await?;

    let table = tables::table_for(panel, &resource, &scope, &session, &user);
    let partial = headers.contains_key("x-inertia-partial-component");
    let state = tables::table_state(panel, slug, &user, &session, &table, &raw, partial);
    let mut block = table.render(&scope, &state, resource.source().as_ref()).await?;

    if let Value::Object(object) = &mut block {
        object.insert("key".into(), json!("table"));
        object.insert("component".into(), json!("table"));
    }

    let plural = resource.plural_model_label().to_owned();
    let list_url = panel.url(slug);

    let header_actions = if table.header_actions.is_empty() && resource.can(Ability::Create, &scope).await {
        vec![create_action(resource.model_label(), panel.url(&format!("{slug}/create")))]
    } else {
        table.header_actions.clone()
    };

    let title = headline(&plural);
    let token = Context::new(&panel.id, Some(slug), "list", None, user.key.clone()).seal()?;
    let (content, extra) = dashboard::list_widgets(&scope, headers, query, resource.header_widgets(), resource.footer_widgets(), block).await?;
    let page = json!({
        "class": format!("{slug}/list"),
        "layout": "app",
        "title": title,
        "heading": title,
        "breadcrumbs": [{ "label": title, "url": list_url }, { "label": "List" }],
        "headerActions": header_actions.iter().map(|action| action.schema_for(None, &scope)).collect::<Vec<_>>(),
        "content": content,
        "token": token,
    });
    let url = if raw.is_empty() { list_url } else { format!("{list_url}?{raw}") };

    render_with(panel, &session, &user, &url, page, extra)
}

async fn create<U: HasPanelUser>(panel: &Arc<Panel<U>>, session: Session, user: PanelUser, slug: &str) -> laravel::Result<Response> {
    let resource = top_level(panel, slug)?;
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

async fn edit<U: HasPanelUser>(panel: &Arc<Panel<U>>, session: Session, user: PanelUser, headers: &HeaderMap, slug: &str, key: String, query: HashMap<String, String>) -> laravel::Result<Response> {
    let resource = top_level(panel, slug)?;
    let record = resource.source().find(json!(key), Vec::new()).await?.or_abort(404)?;
    let scope = scope_for(panel, user.clone()).with_operation(Operation::Edit).with_record(record.clone());

    authorize(resource.as_ref(), Ability::Update, &scope).await?;

    let form = resource.form(&scope);
    let state = form.state_of(&record, &scope);
    let name = record_title(resource.as_ref(), &record);
    let title = format!("Edit {name}");
    let list_url = panel.url(slug);
    let actions = form_actions("save", "Save changes", &list_url);

    let mut content = vec![form.block(&scope, "edit", state, actions)];
    let extra = relation_managers::blocks(&resource, &scope, &record, headers, query, &mut content).await?;
    let page = json!({
        "class": format!("{slug}/edit"),
        "layout": "app",
        "title": title,
        "heading": title,
        "breadcrumbs": [{ "label": headline(resource.plural_model_label()), "url": list_url }, { "label": name }, { "label": "Edit" }],
        "content": content,
        "token": Context::new(&panel.id, Some(slug), "edit", Some(record.key.clone()), user.key.clone()).seal()?,
        "record": record.key,
    });

    render_with(panel, &session, &user, &edit_url(panel, resource.as_ref(), &key), page, extra)
}

fn form_actions(action: &str, label: &str, cancel_url: &str) -> Vec<Value> {
    vec![
        json!({ "type": "Action", "name": action, "label": label, "color": "primary", "variant": "button", "hasAction": true, "keyBindings": ["mod+s"] }),
        json!({ "type": "Action", "name": "cancel", "label": "Cancel", "color": "gray", "variant": "button", "url": cancel_url }),
    ]
}

fn render<U: HasPanelUser>(panel: &Panel<U>, session: &Session, user: &PanelUser, url: &str, page: Value) -> laravel::Result<Response> {
    render_with(panel, session, user, url, page, Vec::new())
}

/// Renders a page with more props: deferred (`alfakitLazy`) or optional (`alfakitPoll`) ones.
fn render_with<U: HasPanelUser>(panel: &Panel<U>, session: &Session, user: &PanelUser, url: &str, page: Value, extra: Vec<(&'static str, laravel::inertia::Prop)>) -> laravel::Result<Response> {
    let errors = session.get::<Value>(ERRORS_KEY).filter(Value::is_object).unwrap_or_else(|| json!({}));
    let mut rendered = laravel::inertia::render(
        COMPONENT,
        json!({
            "errors": errors,
            "alfakit": panel.shared(url, user),
            "page": page,
            "alfakitAppearance": "system",
            "alfakitSidebarOpen": null,
        }),
    );

    for (name, prop) in extra {
        rendered = rendered.with(name, prop);
    }

    Ok(rendered.into_response())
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
async fn action<U: HasPanelUser>(panel: &Arc<Panel<U>>, user: PanelUser, session: Session, inertia: Inertia, headers: HeaderMap, body: Value) -> laravel::Result<Response> {
    let context = Context::open(body["token"].as_str(), &panel.id, &user.key).map_err(rejected)?;

    if context.page == dashboard::PAGE {
        return dashboard::action(panel, user, session, inertia, headers, body).await;
    }

    if body["component"].as_str().is_some_and(|component| component.starts_with(relation_managers::PREFIX)) {
        return relation_managers::action(panel, &context, user, session, inertia, body).await;
    }

    if context.parent.is_some() {
        return nested::action(panel, &context, user, session, inertia, body).await;
    }

    // Actions inside widgets (table widget rows, a chart's empty state) are not served yet:
    // never run a resource's action for them.
    if body["component"].as_str().is_some_and(|component| component.starts_with("widget:")) {
        return Err(laravel::abort(404));
    }

    let slug = context.resource.clone().or_abort(404)?;
    let resource = top_level(panel, &slug)?;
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
        ("list", _) if tables::is_bulk(&body) => {
            return tables::bulk_action(panel, user, &session, &inertia, &resource, &name, &body).await;
        }
        ("list", _) => {
            // A row action names its record; the token only says which list it came from.
            let key = body.get("record").cloned().filter(|key| !key.is_null()).or_abort(400)?;
            let record = resource.source().find(key, Vec::new()).await?.or_abort(404)?;
            let scope = scope_for(panel, user.clone()).with_record(record.clone());
            let mut table = resource.table(&scope);
            table.record_actions = row_actions(panel, &resource, &table);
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
async fn modal<U: HasPanelUser>(panel: &Arc<Panel<U>>, user: PanelUser, session: &Session, query: HashMap<String, String>) -> laravel::Result<Response> {
    let context = Context::open(query.get("token").map(String::as_str), &panel.id, &user.key).map_err(rejected)?;

    if context.page == dashboard::PAGE {
        return dashboard::modal(panel, user, session, &query);
    }

    if query.get("component").is_some_and(|component| component.starts_with(relation_managers::PREFIX)) {
        return relation_managers::modal(panel, &context, user, &query).await;
    }

    if context.parent.is_some() {
        return nested::modal(panel, &context, user, &query).await;
    }

    if query.get("component").is_some_and(|component| component.starts_with("widget:")) {
        return Err(laravel::abort(404));
    }

    if tables::is_bulk_query(&query) {
        return tables::bulk_modal(panel, user, session, &query).await;
    }

    let resource = top_level(panel, context.resource.as_deref().unwrap_or_default())?;
    let key = query.get("record").cloned().or_abort(400)?;
    let record = resource.source().find(json!(key), Vec::new()).await?.or_abort(404)?;
    let scope = scope_for(panel, user).with_record(record.clone());
    let mut table = resource.table(&scope);
    table.record_actions = row_actions(panel, &resource, &table);
    let name = query.get("action").cloned().unwrap_or_default();
    let action = table.record_actions.iter().find(|action| action.name() == name && action.modal_options().is_some()).or_abort(404)?;

    if context.page != "list" || !action.is_visible_for(Some(&record), &scope) {
        return Err(laravel::abort(404));
    }

    Ok(Json(action.modal_schema(Some(&record), Some(record_title(resource.as_ref(), &record)))).into_response())
}

async fn logout<U: HasPanelUser>(panel: &Panel<U>, auth: Auth<U>) -> laravel::Result<Response> {
    auth.logout().await?;

    let login = panel.login_url.clone().unwrap_or_else(|| panel.url("login"));

    Ok(Redirect::to(login).with_status(StatusCode::SEE_OTHER).into_response())
}
