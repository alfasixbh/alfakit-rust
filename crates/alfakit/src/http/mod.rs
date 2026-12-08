//! The panel's routes: the list, create and edit pages of every resource, and the internal
//! endpoints the renderers call (`_alfakit/actions`, `_alfakit/actions/modal`).

mod actions;
mod inertia;

use std::collections::HashMap;
use std::sync::Arc;

use laravel::auth::{Auth, Authenticate};
use laravel::axum::extract::Query as RawQuery;
use laravel::http::{IntoResponse, Json, Redirect, Response, StatusCode};
use laravel::inertia::Inertia;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::{Action, create_action, delete_action, edit_action};
use crate::panel::{HasPanelUser, Panel};
use crate::record::Record;
use crate::resource::{Ability, Resource};
use crate::scope::{Operation, PanelUser, Scope};
use crate::support::headline;
use crate::tables::TableState;
use actions::ERRORS_KEY;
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
                async move { actions::action(&p, user.panel_user(), session, inertia, body).await }
            });

            let p = panel.clone();
            route.get("/_alfakit/actions/modal", move |Authenticated(user): Authenticated<U>, RawQuery(query): RawQuery<HashMap<String, String>>| {
                let p = p.clone();
                async move { actions::modal(&p, user.panel_user(), query).await }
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

/// The table's row actions: the resource's own, or Edit and Delete.
fn row_actions<U: HasPanelUser>(panel: &Arc<Panel<U>>, resource: &Arc<dyn Resource>, table: &crate::tables::Table) -> Vec<Action> {
    if !table.record_actions.is_empty() {
        return table.record_actions.clone();
    }

    let base = panel.url(resource.slug());

    vec![edit_action(move |record| format!("{base}/{}/edit", record.key_string())), delete_action()]
}

async fn list<U: HasPanelUser>(panel: &Arc<Panel<U>>, session: Session, user: PanelUser, slug: &str, query: HashMap<String, String>) -> laravel::Result<Response> {
    let resource = panel.find(slug).or_abort(404)?.clone();
    let scope = scope_for(panel, user.clone());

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

    let page = json!({
        "class": format!("{slug}/edit"),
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

async fn logout<U: HasPanelUser>(panel: &Panel<U>, auth: Auth<U>) -> laravel::Result<Response> {
    auth.logout().await?;

    let login = panel.login_url.clone().unwrap_or_else(|| panel.url("login"));

    Ok(Redirect::to(login).with_status(StatusCode::SEE_OTHER).into_response())
}
