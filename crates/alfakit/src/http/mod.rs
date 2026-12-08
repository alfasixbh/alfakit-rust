//! The panel's routes: the dashboard, custom pages, the list, create and edit pages of every
//! resource, the authentication pages, and the internal endpoints the renderers call
//! (`_alfakit/actions`, `_alfakit/actions/modal`, `_alfakit/locale`, `_alfakit/global-search`,
//! `_alfakit/command-palette`).
//!
//! Every panel route runs [`middleware::PanelVisit`] first: it finds the user and the request's
//! language and hands them to the handlers as a [`Visit`]. Pages for signed-in users add
//! [`middleware::PanelAuthenticate`], which sends guests to *this* panel's sign-in page (so
//! several panels with their own login pages work side by side).

mod auth;
mod endpoints;
mod inertia;
mod middleware;

use std::collections::HashMap;
use std::sync::Arc;

use laravel::auth::{Auth, Passwords};
use laravel::axum::Extension;
use laravel::axum::extract::Query as RawQuery;
use laravel::http::{IntoResponse, Json, Redirect, Response, StatusCode};
use laravel::inertia::Inertia;
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::actions::{Action, ActionCall, ActionOutcome, create_action, delete_action, edit_action};
use crate::panel::{HasPanelUser, Panel, Visit};
use crate::record::Record;
use crate::resource::{Ability, Resource};
use crate::scope::{Operation, Scope};
use crate::support::headline;
use crate::tables::TableState;
use crate::token::Context;

const COMPONENT: &str = "Alfakit/Page";

/// The context token `page` of the dashboard.
pub(crate) const DASHBOARD: &str = "AlfaSix\\Alfakit\\Pages\\Dashboard";

/// The context token `page` of a custom page.
fn page_class(slug: &str) -> String {
    format!("page:{slug}")
}

impl<U: HasPanelUser> Panel<U> {
    /// Registers the panel's pages and internal endpoints, with the panel's own Inertia
    /// middleware (root view and shared props).
    pub fn routes(self, route: &mut Router) {
        let panel = Arc::new(self);
        let prefix = format!("/{}", panel.path);
        let inertia = inertia::PanelInertia { root_view: panel.root_view.clone() };
        let visit = middleware::PanelVisit { panel: panel.clone() };

        route.prefix(&prefix).middleware(laravel::inertia::middleware(inertia)).middleware(visit).group(|route| {
            // Guests and users: authentication pages, the action endpoint (it authorises from
            // the context token), the language switch and logout.
            auth::routes(route, &panel);

            let p = panel.clone();
            route.post("/_alfakit/actions", move |auth: Auth<U>, Extension(visit): Extension<Visit>, session: Session, inertia: Inertia, passwords: Result<Passwords<U>, laravel::Error>, Json(body): Json<Value>| {
                let p = p.clone();
                async move { action(&p, auth, visit, session, inertia, passwords, body).await }
            });

            endpoints::guest_routes(route, &panel);

            // Signed-in users only.
            let authenticate = middleware::PanelAuthenticate { login: panel.login_page_url() };

            route.middleware(authenticate).group(|route| {
                endpoints::routes(route, &panel);

                let p = panel.clone();
                route.get("/", move |Extension(visit): Extension<Visit>, session: Session| {
                    let p = p.clone();
                    async move { dashboard(&p, &visit, session).await }
                });

                let p = panel.clone();
                route.get("/_alfakit/actions/modal", move |Extension(visit): Extension<Visit>, RawQuery(query): RawQuery<HashMap<String, String>>| {
                    let p = p.clone();
                    async move { modal(&p, &visit, query).await }
                });

                let p = panel.clone();
                route.get("/{resource}", move |Extension(visit): Extension<Visit>, session: Session, Params(slug): Params<String>, RawQuery(query): RawQuery<HashMap<String, String>>| {
                    let p = p.clone();
                    async move {
                        match p.find_page(&slug) {
                            Some(page) => custom_page(&p, page.clone(), &visit, session).await,
                            None => list(&p, session, &visit, &slug, query).await,
                        }
                    }
                });

                let p = panel.clone();
                route.get("/{resource}/create", move |Extension(visit): Extension<Visit>, session: Session, Params(slug): Params<String>| {
                    let p = p.clone();
                    async move { create(&p, session, &visit, &slug).await }
                });

                let p = panel.clone();
                route.get("/{resource}/{record}/edit", move |Extension(visit): Extension<Visit>, session: Session, Params((slug, record)): Params<(String, String)>| {
                    let p = p.clone();
                    async move { edit(&p, session, &visit, &slug, record).await }
                });
            });
        });
    }
}

// ---------------------------------------------------------------- pages

fn scope_for<U: HasPanelUser>(panel: &Panel<U>, visit: &Visit) -> Scope {
    panel.scope(visit)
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

/// The user's key, or `null` for a guest (context tokens of guest pages carry `null`).
fn user_key(visit: &Visit) -> Value {
    visit.user.as_ref().map_or(Value::Null, |user| user.key.clone())
}

/// The table's row actions: the resource's own, or Edit and Delete.
fn row_actions<U: HasPanelUser>(panel: &Arc<Panel<U>>, resource: &Arc<dyn Resource>, table: &crate::tables::Table) -> Vec<Action> {
    if !table.record_actions.is_empty() {
        return table.record_actions.clone();
    }

    let base = panel.url(resource.slug());

    vec![edit_action(move |record| format!("{base}/{}/edit", record.key_string())), delete_action()]
}

/// `GET /{panel}`: the dashboard, or the first resource without one.
async fn dashboard<U: HasPanelUser>(panel: &Arc<Panel<U>>, visit: &Visit, session: Session) -> laravel::Result<Response> {
    let Some(dashboard) = &panel.dashboard else {
        let first = panel.resources.first().map(|resource| resource.slug().to_owned()).unwrap_or_default();

        return Ok(Redirect::to(panel.url(&first)).into_response());
    };

    let scope = scope_for(panel, visit);
    let title = dashboard.title.clone().unwrap_or_else(|| scope.t("panel.dashboard.title"));
    let content = match &dashboard.content {
        Some(content) => content(scope.clone()).await?,
        None => Vec::new(),
    };
    let page = json!({
        "class": DASHBOARD,
        "layout": "app",
        "title": title,
        "heading": title,
        "content": content,
        "token": Context::new(&panel.id, None, DASHBOARD, None, user_key(visit)).seal()?,
    });

    render(panel, &session, visit, page)
}

/// `GET /{panel}/{slug}` of a custom page.
async fn custom_page<U: HasPanelUser>(panel: &Arc<Panel<U>>, page: Arc<dyn crate::pages::Page>, visit: &Visit, session: Session) -> laravel::Result<Response> {
    let scope = scope_for(panel, visit);

    if !page.can_access(&scope).await {
        return Err(laravel::abort(403));
    }

    let title = page.title(&scope);
    let mut schema = json!({
        "class": page_class(page.slug()),
        "layout": page.layout(),
        "title": title,
        "heading": page.heading(&scope).unwrap_or_else(|| title.clone()),
    });

    if let Some(subheading) = page.subheading(&scope) {
        schema["subheading"] = json!(subheading);
    }
    if let Some(width) = page.max_content_width() {
        schema["maxContentWidth"] = json!(width);
    }

    let actions: Vec<Value> = page.header_actions(&scope).iter().filter(|action| action.is_visible_for(None, &scope)).map(|action| action.schema_for(None, &scope)).collect();
    if !actions.is_empty() {
        schema["headerActions"] = Value::Array(actions);
    }

    schema["content"] = Value::Array(page.content(&scope).await?);
    schema["token"] = json!(Context::new(&panel.id, None, &page_class(page.slug()), None, user_key(visit)).seal()?);

    render(panel, &session, visit, schema)
}

async fn list<U: HasPanelUser>(panel: &Arc<Panel<U>>, session: Session, visit: &Visit, slug: &str, query: HashMap<String, String>) -> laravel::Result<Response> {
    let resource = panel.find(slug).or_abort(404)?.clone();
    let scope = scope_for(panel, visit);

    authorize(resource.as_ref(), Ability::ViewAny, &scope).await?;

    let mut table = resource.table(&scope);
    table.record_actions = row_actions(panel, &resource, &table);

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
    let token = Context::new(&panel.id, Some(slug), "list", None, user_key(visit)).seal()?;
    let page = json!({
        "class": format!("{slug}/list"),
        "layout": "app",
        "title": title,
        "heading": title,
        "breadcrumbs": [{ "label": title, "url": list_url }, { "label": scope.t("panel.resources.list") }],
        "headerActions": header_actions.iter().map(|action| action.schema_for(None, &scope)).collect::<Vec<_>>(),
        "content": [block],
        "token": token,
    });

    render(panel, &session, visit, page)
}

async fn create<U: HasPanelUser>(panel: &Arc<Panel<U>>, session: Session, visit: &Visit, slug: &str) -> laravel::Result<Response> {
    let resource = panel.find(slug).or_abort(404)?.clone();
    let scope = scope_for(panel, visit).with_operation(Operation::Create);

    authorize(resource.as_ref(), Ability::Create, &scope).await?;

    let form = resource.form(&scope);
    let state = form.default_state(&scope);
    let title = scope.t_with("panel.resources.create.title", &[("label", resource.model_label())]);
    let list_url = panel.url(slug);
    let actions = form_actions(&scope, "create", &scope.t("forms.actions.create"), &list_url);

    let page = json!({
        "class": format!("{slug}/create"),
        "layout": "app",
        "title": title,
        "heading": title,
        "breadcrumbs": [{ "label": headline(resource.plural_model_label()), "url": list_url }, { "label": scope.t("panel.resources.create.breadcrumb") }],
        "content": [form.block(&scope, "create", state, actions)],
        "token": Context::new(&panel.id, Some(slug), "create", None, user_key(visit)).seal()?,
    });

    render(panel, &session, visit, page)
}

async fn edit<U: HasPanelUser>(panel: &Arc<Panel<U>>, session: Session, visit: &Visit, slug: &str, key: String) -> laravel::Result<Response> {
    let resource = panel.find(slug).or_abort(404)?.clone();
    let record = resource.source().find(json!(key), Vec::new()).await?.or_abort(404)?;
    let scope = scope_for(panel, visit).with_operation(Operation::Edit).with_record(record.clone());

    authorize(resource.as_ref(), Ability::Update, &scope).await?;

    let form = resource.form(&scope);
    let state = form.state_of(&record, &scope);
    let name = record_title(resource.as_ref(), &record);
    let title = scope.t_with("panel.resources.edit.title", &[("label", &name)]);
    let list_url = panel.url(slug);
    let actions = form_actions(&scope, "save", &scope.t("forms.actions.save"), &list_url);

    let page = json!({
        "class": format!("{slug}/edit"),
        "layout": "app",
        "title": title,
        "heading": title,
        "breadcrumbs": [{ "label": headline(resource.plural_model_label()), "url": list_url }, { "label": name }, { "label": scope.t("panel.resources.edit.breadcrumb") }],
        "content": [form.block(&scope, "edit", state, actions)],
        "token": Context::new(&panel.id, Some(slug), "edit", Some(record.key.clone()), user_key(visit)).seal()?,
        "record": record.key,
    });

    render(panel, &session, visit, page)
}

fn form_actions(scope: &Scope, action: &str, label: &str, cancel_url: &str) -> Vec<Value> {
    vec![
        json!({ "type": "Action", "name": action, "label": label, "color": "primary", "variant": "button", "hasAction": true, "keyBindings": ["mod+s"] }),
        json!({ "type": "Action", "name": "cancel", "label": scope.t("forms.actions.cancel"), "color": "gray", "variant": "button", "url": cancel_url }),
    ]
}

/// Renders an `Alfakit/Page` with the panel's shared props for this visit.
pub(crate) fn render<U: HasPanelUser>(panel: &Panel<U>, session: &Session, visit: &Visit, page: Value) -> laravel::Result<Response> {
    let errors = session.get::<Value>(ERRORS_KEY).filter(Value::is_object).unwrap_or_else(|| json!({}));

    Ok(laravel::inertia::render(
        COMPONENT,
        json!({
            "errors": errors,
            "alfakit": panel.shared(visit),
            "page": page,
            "alfakitAppearance": "system",
            "alfakitSidebarOpen": null,
        }),
    )
    .into_response())
}

// ---------------------------------------------------------------- internal endpoints

fn rejected(rejection: crate::token::Rejection) -> laravel::Error {
    laravel::abort(rejection.status())
}

/// `POST _alfakit/actions`: runs a form, page or row action, as an Inertia visit. Guests may
/// only run the actions of the authentication pages; the context token says which page.
async fn action<U: HasPanelUser>(
    panel: &Arc<Panel<U>>,
    auth: Auth<U>,
    visit: Visit,
    session: Session,
    inertia: Inertia,
    passwords: Result<Passwords<U>, laravel::Error>,
    body: Value,
) -> laravel::Result<Response> {
    let context = Context::open(body["token"].as_str(), &panel.id, &user_key(&visit)).map_err(rejected)?;
    let name = body["action"].as_str().unwrap_or_default().to_owned();
    let data = body["data"].as_object().cloned().unwrap_or_default();

    if crate::auth::is_guest_page(&context.page) || context.page == crate::auth::PROFILE {
        return auth::action(panel, auth, &visit, &session, &inertia, passwords, &context.page, &name, data).await;
    }

    // Everything else is for signed-in users.
    let Some(user) = visit.user.clone() else {
        return Err(laravel::abort(401));
    };
    let _ = user;

    if let Some(slug) = context.page.strip_prefix("page:") {
        let page = panel.find_page(slug).or_abort(404)?.clone();
        let scope = scope_for(panel, &visit);

        if !page.can_access(&scope).await {
            return Err(laravel::abort(403));
        }

        let action = page.header_actions(&scope).into_iter().find(|action| action.name() == name).or_abort(404)?;
        if !action.is_visible_for(None, &scope) {
            return Err(laravel::abort(403));
        }
        let handler = action.handler().or_abort(404)?.clone();
        let outcome = handler(ActionCall { scope, record: None, data, source: Arc::new(crate::pages::NoRecords) }).await?;

        return Ok(finish(&inertia, &name, outcome));
    }

    let slug = context.resource.clone().or_abort(404)?;
    let resource = panel.find(&slug).or_abort(404)?.clone();

    let outcome = match (context.page.as_str(), name.as_str()) {
        ("create", "create") => {
            let scope = scope_for(panel, &visit).with_operation(Operation::Create).with_state(data.clone());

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

            ActionOutcome::notify(scope.t("forms.actions.created")).redirect(edit_url(panel, resource.as_ref(), &key))
        }
        ("edit", "save") => {
            let key = context.record.clone().or_abort(400)?;
            let record = resource.source().find(key.clone(), Vec::new()).await?.or_abort(404)?;
            let scope = scope_for(panel, &visit).with_operation(Operation::Edit).with_record(record).with_state(data.clone());

            authorize(resource.as_ref(), Ability::Update, &scope).await?;

            let values = match resource.form(&scope).validated(&data, &scope).await? {
                Ok(values) => values,
                Err(errors) => return Ok(back_with_errors(&session, &inertia, errors)),
            };

            resource.source().update(key, values).await?;

            ActionOutcome::notify(scope.t("forms.actions.saved"))
        }
        ("list", _) => {
            // A row action names its record; the token only says which list it came from.
            let key = body.get("record").cloned().filter(|key| !key.is_null()).or_abort(400)?;
            let record = resource.source().find(key, Vec::new()).await?.or_abort(404)?;
            let scope = scope_for(panel, &visit).with_record(record.clone());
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

    Ok(finish(&inertia, &name, outcome))
}

/// Flashes the action's toast and result, then redirects (or goes back).
fn finish(inertia: &Inertia, name: &str, outcome: ActionOutcome) -> Response {
    notify(inertia, name, &outcome);

    match outcome.redirect {
        Some(url) => Redirect::to(url).into_response(),
        None => inertia.back().into_response(),
    }
}

/// The session key the panel keeps a form's errors under for the next page. The panel's routes
/// run inside the application's own Inertia middleware too, which would take Inertia's error
/// bags first, so the panel hands its errors over itself and sends them in the page's props.
const ERRORS_KEY: &str = "alfakit.errors";

pub(crate) fn back_with_errors(session: &Session, inertia: &Inertia, errors: Map<String, Value>) -> Response {
    session.flash(ERRORS_KEY, Value::Object(errors));

    inertia.back().into_response()
}

/// The toast and the action result the next page carries in its `flash`.
pub(crate) fn notify(inertia: &Inertia, action: &str, outcome: &ActionOutcome) {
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
async fn modal<U: HasPanelUser>(panel: &Arc<Panel<U>>, visit: &Visit, query: HashMap<String, String>) -> laravel::Result<Response> {
    let context = Context::open(query.get("token").map(String::as_str), &panel.id, &user_key(visit)).map_err(rejected)?;
    let resource = panel.find(context.resource.as_deref().unwrap_or_default()).or_abort(404)?.clone();
    let key = query.get("record").cloned().or_abort(400)?;
    let record = resource.source().find(json!(key), Vec::new()).await?.or_abort(404)?;
    let scope = scope_for(panel, visit).with_record(record.clone());
    let mut table = resource.table(&scope);
    table.record_actions = row_actions(panel, &resource, &table);
    let name = query.get("action").cloned().unwrap_or_default();
    let action = table.record_actions.iter().find(|action| action.name() == name && action.modal_options().is_some()).or_abort(404)?;

    if context.page != "list" || !action.is_visible_for(Some(&record), &scope) {
        return Err(laravel::abort(404));
    }

    Ok(Json(action.modal_schema(Some(&record), Some(record_title(resource.as_ref(), &record)))).into_response())
}

/// `POST /{panel}/logout`: signs out, then to the sign-in page.
pub(crate) async fn logout<U: HasPanelUser>(panel: &Panel<U>, auth: Auth<U>) -> laravel::Result<Response> {
    auth.logout().await?;

    let login = panel.login_page_url().unwrap_or_else(|| "/".to_owned());

    Ok(Redirect::to(login).with_status(StatusCode::SEE_OTHER).into_response())
}
