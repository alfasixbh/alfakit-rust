//! The panel's routes: the dashboard, custom pages, the list, create, view and edit pages of
//! every resource (and of nested resources), the authentication pages, and the internal
//! endpoints the renderers call (`_alfakit/actions`, `_alfakit/actions/modal`,
//! `_alfakit/schema/validate`, `_alfakit/table/*`, `_alfakit/notifications`, `_alfakit/locale`,
//! `_alfakit/global-search`, `_alfakit/command-palette`).
//!
//! Every panel route runs [`middleware::PanelVisit`] first: it finds the user and the request's
//! language and hands them to the handlers as a [`Visit`]. Pages for signed-in users add
//! [`middleware::PanelAuthenticate`], which sends guests to *this* panel's sign-in page (so
//! several panels with their own login pages work side by side).

mod actions;
mod auth;
mod dashboard;
mod endpoints;
mod inertia;
mod middleware;
mod nested;
mod notifications;
mod query;
mod refresh;
mod relation_managers;
mod tables;
mod uploads;

use std::collections::HashMap;
use std::sync::Arc;

use laravel::auth::{Auth, Passwords};
use laravel::axum::Extension;
use laravel::axum::extract::Query as RawQuery;
use laravel::axum::extract::RawQuery as QueryString;
use laravel::axum::http::HeaderMap;
use laravel::http::{IntoResponse, Json, Redirect, Response, StatusCode};
use laravel::inertia::Inertia;
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::actions::{ActionContext, ActionItem, ActionOutcome, DeleteAction, EditAction, ViewAction, schemas};
use crate::panel::{HasPanelUser, Panel, Visit};
use crate::record::Record;
use crate::resource::{Ability, Resource};
use crate::scope::{Operation, PanelUser, Scope};
use crate::support::headline;
use crate::token::Context;

const COMPONENT: &str = "Alfakit/Page";

/// The context token `page` of a custom page.
fn page_class(slug: &str) -> String {
    format!("page:{slug}")
}

/// The signed-in user of a visit on a page for users ([`middleware::PanelAuthenticate`] lets
/// only them through).
fn signed_in(visit: &Visit) -> PanelUser {
    visit.user.clone().unwrap_or_default()
}

impl<U: HasPanelUser> Panel<U> {
    /// Registers the panel's pages and internal endpoints, with the panel's own Inertia
    /// middleware (root view and shared props).
    ///
    /// # Panics
    ///
    /// When resources or pages collide ([`Panel::validate`]): two resources with one slug, a
    /// custom page on a resource's URL, a nested resource on its parent's edit page. One of
    /// them would otherwise never be reached.
    pub fn routes(self, route: &mut Router) {
        if let Err(error) = self.validate() {
            panic!("alfakit: {error}");
        }

        let panel = Arc::new(self);
        let prefix = format!("/{}", panel.path);
        let inertia = inertia::PanelInertia { root_view: panel.root_view.clone() };
        let visit = middleware::PanelVisit { panel: panel.clone() };

        route
            .prefix(&prefix)
            .without_middleware::<laravel::http::middleware::PreventRequestForgery>()
            .middleware(middleware::PanelForgery)
            .middleware(middleware::PreserveFlashData)
            .middleware(laravel::inertia::middleware(inertia))
            .middleware(visit)
            .group(|route| {
                // Guests and users: authentication pages, the action endpoint (it authorises from
                // the context token), the language switch and logout.
                auth::routes(route, &panel);

                let p = panel.clone();
                route.post(
                    "/_alfakit/actions",
                    move |auth: Auth<U>,
                          Extension(visit): Extension<Visit>,
                          ip: Option<Extension<middleware::ClientIp>>,
                          session: Session,
                          inertia: Inertia,
                          headers: HeaderMap,
                          passwords: Result<Passwords<U>, laravel::Error>,
                          Json(body): Json<Value>| {
                        let p = p.clone();
                        async move { action(&p, auth, visit, ip.map(|Extension(ip)| ip.0), session, inertia, headers, passwords, body).await }
                    },
                );

                endpoints::guest_routes(route, &panel);

                // Signed-in users only.
                let authenticate = middleware::PanelAuthenticate { login: panel.login_page_url() };

                route.middleware(authenticate).group(|route| {
                    endpoints::routes(route, &panel);
                    tables::routes(route, &panel);

                    refresh::routes(route, &panel);
                    uploads::routes(route, &panel);

                    let p = panel.clone();
                    route.get("/", move |Extension(visit): Extension<Visit>, session: Session, headers: HeaderMap, RawQuery(query): RawQuery<HashMap<String, String>>| {
                        let p = p.clone();
                        async move {
                            match p.dashboard.clone() {
                                Some(board) => dashboard::show(&p, &board, session, &visit, &headers, query).await,
                                None => Ok(first_resource(&p)),
                            }
                        }
                    });

                    let p = panel.clone();
                    route.get("/_alfakit/actions/modal", move |Extension(visit): Extension<Visit>, session: Session, QueryString(raw): QueryString| {
                        let p = p.clone();
                        async move { modal(&p, &visit, session, query::parse(raw.as_deref().unwrap_or_default())).await }
                    });

                    let p = panel.clone();
                    route.post("/_alfakit/actions/modal", move |Extension(visit): Extension<Visit>, session: Session, Json(body): Json<Value>| {
                        let p = p.clone();
                        async move { modal(&p, &visit, session, body).await }
                    });

                    route.get("/_alfakit/actions/download/{id}", move |Extension(visit): Extension<Visit>, Params(id): Params<String>| async move { actions::download(signed_in(&visit), id).await });

                    route.get("/_alfakit/notifications", move |Extension(visit): Extension<Visit>, QueryString(raw): QueryString| async move {
                        let page = raw.as_deref().map(query::parse).and_then(|query| query.get("page").and_then(Value::as_str).map(str::to_owned));
                        notifications::index::<U>(signed_in(&visit), page).await
                    });

                    route.post("/_alfakit/notifications/read-all", move |Extension(visit): Extension<Visit>| async move { notifications::read_all::<U>(signed_in(&visit)).await });

                    route.post("/_alfakit/notifications/{notification}/read", move |Extension(visit): Extension<Visit>, Params(id): Params<String>, body: laravel::axum::body::Bytes| async move {
                        notifications::mark::<U>(signed_in(&visit), id, serde_json::from_slice(&body).unwrap_or(Value::Null)).await
                    });

                    route.delete("/_alfakit/notifications", move |Extension(visit): Extension<Visit>| async move { notifications::destroy_all::<U>(signed_in(&visit)).await });

                    let p = panel.clone();
                    route.post("/_alfakit/schema/validate", move |Extension(visit): Extension<Visit>, Json(body): Json<Value>| {
                        let p = p.clone();
                        async move { validate_step(&p, &visit, body).await }
                    });

                    // A custom page, or a resource's list.
                    let p = panel.clone();
                    route.get(
                        "/{resource}",
                        move |Extension(visit): Extension<Visit>,
                              session: Session,
                              headers: HeaderMap,
                              Params(slug): Params<String>,
                              RawQuery(query): RawQuery<HashMap<String, String>>,
                              QueryString(raw): QueryString| {
                            let p = p.clone();
                            async move {
                                match p.find_page(&slug) {
                                    Some(page) => custom_page(&p, page.clone(), &visit, session).await,
                                    None => list(&p, session, &visit, &headers, &slug, query, raw.unwrap_or_default()).await,
                                }
                            }
                        },
                    );

                    let p = panel.clone();
                    route.get("/{resource}/create", move |Extension(visit): Extension<Visit>, session: Session, Params(slug): Params<String>| {
                        let p = p.clone();
                        async move { create(&p, session, &visit, &slug).await }
                    });

                    let p = panel.clone();
                    route.get("/{resource}/{record}", move |Extension(visit): Extension<Visit>, session: Session, Params((slug, record)): Params<(String, String)>| {
                        let p = p.clone();
                        async move { view(&p, session, &visit, &slug, record).await }
                    });

                    // Nested resources: `/posts/{post}/comments`, `…/create`, `…/{child_record}/edit`.
                    let p = panel.clone();
                    route.get(
                        "/{resource}/{record}/{child}",
                        move |Extension(visit): Extension<Visit>, session: Session, Params(path): Params<(String, String, String)>, RawQuery(query): RawQuery<HashMap<String, String>>| {
                            let p = p.clone();
                            async move { nested::list(&p, session, &visit, path, query).await }
                        },
                    );

                    let p = panel.clone();
                    route.get("/{resource}/{record}/{child}/create", move |Extension(visit): Extension<Visit>, session: Session, Params(path): Params<(String, String, String)>| {
                        let p = p.clone();
                        async move { nested::create(&p, session, &visit, path).await }
                    });

                    let p = panel.clone();
                    route.get(
                        "/{resource}/{record}/{child}/{child_record}/edit",
                        move |Extension(visit): Extension<Visit>, session: Session, Params(path): Params<(String, String, String, String)>| {
                            let p = p.clone();
                            async move { nested::edit(&p, session, &visit, path).await }
                        },
                    );

                    let p = panel.clone();
                    route.get(
                        "/{resource}/{record}/edit",
                        move |Extension(visit): Extension<Visit>,
                              session: Session,
                              headers: HeaderMap,
                              Params((slug, record)): Params<(String, String)>,
                              RawQuery(query): RawQuery<HashMap<String, String>>| {
                            let p = p.clone();
                            async move { edit(&p, session, &visit, &headers, &slug, record, query).await }
                        },
                    );
                });
            });
    }
}

// ---------------------------------------------------------------- pages

/// `GET /{panel}` without a dashboard: the first resource.
fn first_resource<U: HasPanelUser>(panel: &Panel<U>) -> Response {
    let first = panel.resources.first().map(|resource| resource.slug().to_owned()).unwrap_or_default();

    Redirect::to(panel.url(&first)).into_response()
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

    let items: Vec<ActionItem> = page.header_actions(&scope).into_iter().map(Into::into).collect();
    let actions = schemas(&items, &ActionContext::new(scope.clone()).with_owner(Some(actions::page_owner())));
    if !actions.is_empty() {
        schema["headerActions"] = Value::Array(actions);
    }

    schema["content"] = Value::Array(page.content(&scope).await?);
    schema["token"] = json!(Context::new(&panel.id, None, &page_class(page.slug()), None, user_key(visit)).seal()?);

    render(panel, &session, visit, schema).await
}

/// A resource with pages of its own (nested resources are reached through their parent).
fn top_level<U: HasPanelUser>(panel: &Panel<U>, slug: &str) -> laravel::Result<Arc<dyn Resource>> {
    panel.find(slug).filter(|resource| resource.parent().is_none()).cloned().or_abort(404)
}

/// The scope of a visit: the panel, the user and the request's language.
fn scope_for<U: HasPanelUser>(panel: &Panel<U>, visit: &Visit) -> Scope {
    panel.scope(visit)
}

/// The user's key, or `null` for a guest (context tokens of guest pages carry `null`).
fn user_key(visit: &Visit) -> Value {
    visit.user.as_ref().map_or(Value::Null, |user| user.key.clone())
}

async fn authorize(resource: &dyn Resource, ability: Ability, scope: &Scope) -> laravel::Result<()> {
    if resource.can(ability, scope).await { Ok(()) } else { Err(laravel::abort(403)) }
}

fn record_title(resource: &dyn Resource, record: &Record) -> String {
    resource.record_title_attribute().and_then(|attribute| record.text(attribute)).unwrap_or_else(|| record.key_string())
}

fn edit_url<U: HasPanelUser>(panel: &Panel<U>, resource: &dyn Resource, key: &str) -> String {
    panel.url(&format!("{}/{key}/edit", resource.slug()))
}

/// The table's row actions: the resource's own, or View (with a view page), Edit and Delete.
fn row_actions(resource: &Arc<dyn Resource>, table: &crate::tables::Table, scope: &Scope) -> Vec<ActionItem> {
    if !table.record_actions.is_empty() {
        return table.record_actions.clone();
    }

    let mut actions = Vec::new();

    if resource.infolist(scope).is_some() {
        actions.push(ViewAction::make().into());
    }

    actions.push(EditAction::make().into());
    actions.push(DeleteAction::make().into());
    actions
}

async fn list<U: HasPanelUser>(panel: &Arc<Panel<U>>, session: Session, visit: &Visit, headers: &HeaderMap, slug: &str, query: HashMap<String, String>, raw: String) -> laravel::Result<Response> {
    let resource = top_level(panel, slug)?;
    let user = signed_in(visit);
    let scope = scope_for(panel, visit);

    authorize(resource.as_ref(), Ability::ViewAny, &scope).await?;

    let owner = actions::resource_owner(panel, &resource, &scope, None).await;
    let table = tables::table_for(panel, &resource, &scope, &session, &user).with_action_owner(Some(owner.clone()));
    let partial = headers.contains_key("x-inertia-partial-component");
    let state = tables::table_state(panel, slug, &user, &session, &table, &raw, partial);
    let mut block = table.render(&scope, &state, resource.source().as_ref()).await?;

    if let Value::Object(object) = &mut block {
        object.insert("key".into(), json!("table"));
        object.insert("component".into(), json!("table"));
    }

    let plural = resource.plural_model_label().to_owned();
    let list_url = panel.url(slug);

    let header_actions = schemas(&resource.header_actions("list", &scope), &ActionContext::new(scope.clone()).with_owner(Some(owner)));

    let title = headline(&plural);
    let token = Context::new(&panel.id, Some(slug), "list", None, user.key.clone()).seal()?;
    let (content, extra) = dashboard::list_widgets(&scope, headers, query, resource.header_widgets(), resource.footer_widgets(), block).await?;
    let page = json!({
        "class": format!("{slug}/list"),
        "layout": "app",
        "title": title,
        "heading": title,
        "breadcrumbs": [{ "label": title, "url": list_url }, { "label": scope.t("panel.resources.list") }],
        "headerActions": header_actions,
        "content": content,
        "token": token,
    });
    render_with(panel, &session, visit, page, extra).await
}

async fn create<U: HasPanelUser>(panel: &Arc<Panel<U>>, session: Session, visit: &Visit, slug: &str) -> laravel::Result<Response> {
    let resource = top_level(panel, slug)?;
    let user = signed_in(visit);
    let scope = scope_for(panel, visit).with_operation(Operation::Create);

    authorize(resource.as_ref(), Ability::Create, &scope).await?;

    let form = resource.form(&scope);
    let state = form.default_state(&scope);
    // Conditions on the state (`scope.get(…)`) see the form's own values.
    let scope = scope.with_state(state);
    let form = resource.form(&scope);
    form.load_options(resource.source().as_ref(), &scope).await?;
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
        "content": [form.wizard_block(&scope, "create", state, actions, resource.has_wizard("create"))],
        "token": Context::new(&panel.id, Some(slug), "create", None, user.key.clone()).seal()?,
    });

    render(panel, &session, visit, page).await
}

async fn edit<U: HasPanelUser>(panel: &Arc<Panel<U>>, session: Session, visit: &Visit, headers: &HeaderMap, slug: &str, key: String, query: HashMap<String, String>) -> laravel::Result<Response> {
    let resource = top_level(panel, slug)?;
    let user = signed_in(visit);
    let record = resource.source().find(json!(key), Vec::new()).await?.or_abort(404)?;
    let scope = scope_for(panel, visit).with_operation(Operation::Edit).with_record(record.clone());

    authorize(resource.as_ref(), Ability::Update, &scope).await?;

    let form = resource.form(&scope);
    let state = form.state_of(&record, &scope);
    let scope = scope.with_state(state);
    let form = resource.form(&scope);
    form.load_options(resource.source().as_ref(), &scope).await?;
    let state = form.state_of(&record, &scope);
    let name = record_title(resource.as_ref(), &record);
    let title = scope.t_with("panel.resources.edit.title", &[("label", &name)]);
    let list_url = panel.url(slug);
    let actions = form_actions(&scope, "save", &scope.t("forms.actions.save"), &list_url);
    let owner = actions::resource_owner(panel, &resource, &scope, Some(record.key.clone())).await;
    let mut items: Vec<ActionItem> = Vec::new();

    // The view page's link, as the PHP edit page has it.
    let view_scope = scope.clone().with_operation(Operation::View);
    if resource.infolist(&view_scope).is_some() && resource.can(Ability::View, &view_scope).await {
        items.push(ViewAction::make().into());
    }

    items.extend(resource.header_actions("edit", &scope));
    let header_actions = schemas(&items, &ActionContext::new(scope.clone()).with_record(Some(record.clone())).with_owner(Some(owner)));

    let mut content = vec![form.wizard_block(&scope, "edit", state, actions, resource.has_wizard("edit"))];
    let extra = relation_managers::blocks(&resource, &scope, &record, headers, query, &mut content).await?;
    let page = json!({
        "class": format!("{slug}/edit"),
        "headerActions": header_actions,
        "layout": "app",
        "title": title,
        "heading": title,
        "breadcrumbs": [{ "label": headline(resource.plural_model_label()), "url": list_url }, { "label": name }, { "label": scope.t("panel.resources.edit.breadcrumb") }],
        "content": content,
        "token": Context::new(&panel.id, Some(slug), "edit", Some(record.key.clone()), user.key.clone()).seal()?,
        "record": record.key,
    });

    render_with(panel, &session, visit, page, extra).await
}

async fn view<U: HasPanelUser>(panel: &Arc<Panel<U>>, session: Session, visit: &Visit, slug: &str, key: String) -> laravel::Result<Response> {
    let resource = top_level(panel, slug)?;
    let user = signed_in(visit);
    let bare = scope_for(panel, visit).with_operation(Operation::View);
    // The relationships the entries read (`category.name`) are loaded with the record.
    let with = resource.infolist(&bare).or_abort(404)?.relations(&bare);
    let record = resource.source().find(json!(key), with).await?.or_abort(404)?;
    let scope = bare.with_record(record.clone());

    authorize(resource.as_ref(), Ability::View, &scope).await?;

    let infolist = resource.infolist(&scope).or_abort(404)?;
    let name = record_title(resource.as_ref(), &record);
    let list_url = panel.url(slug);
    let owner = actions::resource_owner(panel, &resource, &scope, Some(record.key.clone())).await;
    let mut items: Vec<ActionItem> = Vec::new();

    if resource.can(Ability::Update, &scope).await {
        items.push(EditAction::make().into());
    }

    items.extend(resource.header_actions("view", &scope));
    let header_actions = schemas(&items, &ActionContext::new(scope.clone()).with_record(Some(record.clone())).with_owner(Some(owner)));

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

    render(panel, &session, visit, page).await
}

fn form_actions(scope: &Scope, action: &str, label: &str, cancel_url: &str) -> Vec<Value> {
    vec![
        json!({ "type": "Action", "name": action, "label": label, "color": "primary", "variant": "button", "hasAction": true, "keyBindings": ["mod+s"] }),
        json!({ "type": "Action", "name": "cancel", "label": scope.t("forms.actions.cancel"), "color": "gray", "variant": "button", "url": cancel_url }),
    ]
}

/// Renders an `Alfakit/Page` with the panel's shared props for this visit.
pub(crate) async fn render<U: HasPanelUser>(panel: &Panel<U>, session: &Session, visit: &Visit, page: Value) -> laravel::Result<Response> {
    render_with(panel, session, visit, page, Vec::new()).await
}

/// Renders a page with more props: deferred (`alfakitLazy`) or optional (`alfakitPoll`) ones.
async fn render_with<U: HasPanelUser>(panel: &Panel<U>, session: &Session, visit: &Visit, page: Value, extra: Vec<(&'static str, laravel::inertia::Prop)>) -> laravel::Result<Response> {
    let unread =
        if let (Some(_), Some(user)) = (&panel.database_notifications, &visit.user) { Some(crate::notifications::database::unread_count(&notifications::notifiable::<U>(user)).await?) } else { None };
    let errors = session.get::<Value>(actions::ERRORS_KEY).filter(Value::is_object).unwrap_or_else(|| json!({}));
    let mut rendered = laravel::inertia::render(
        COMPONENT,
        json!({
            "errors": errors,
            "alfakit": panel.shared_for(visit, unread).await,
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

// ---------------------------------------------------------------- internal endpoints

/// Percent-encodes a query string value.
fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

fn rejected(rejection: crate::token::Rejection) -> laravel::Error {
    laravel::abort(rejection.status())
}

/// `POST _alfakit/actions`: the authentication pages' forms (guests too), then, for signed-in
/// users, the dashboard's filters, the create and edit pages' form buttons of nested
/// resources, widgets (not served), and every other action through [`actions::action`]
/// (custom pages, resource pages and tables, relation managers, nested tables).
#[allow(clippy::too_many_arguments)]
async fn action<U: HasPanelUser>(
    panel: &Arc<Panel<U>>,
    auth: Auth<U>,
    visit: Visit,
    ip: Option<std::net::IpAddr>,
    session: Session,
    inertia: Inertia,
    headers: HeaderMap,
    passwords: Result<Passwords<U>, laravel::Error>,
    body: Value,
) -> laravel::Result<Response> {
    let context = Context::open(body["token"].as_str(), &panel.id, &user_key(&visit)).map_err(rejected)?;

    if crate::auth::is_guest_page(&context.page) || context.page == crate::auth::PROFILE {
        let name = body["action"].as_str().unwrap_or_default().to_owned();
        let data = body["data"].as_object().cloned().unwrap_or_default();

        return auth::action(panel, auth, &visit, ip, &session, &inertia, passwords, &context.page, &name, data).await;
    }

    // Everything else is for signed-in users.
    let user = auth.user().await?.or_abort(401)?;

    if context.page == dashboard::PAGE {
        return dashboard::action(panel, &visit, session, inertia, headers, body).await;
    }

    if context.parent.is_some() && nested::is_page_form(&context, &body) {
        return nested::action(panel, &context, &visit, session, inertia, body).await;
    }

    // Actions inside widgets (table widget rows, a chart's empty state) are not served yet:
    // never run a resource's action for them.
    if body["component"].as_str().is_some_and(|component| component.starts_with("widget:")) {
        return Err(laravel::abort(404));
    }

    actions::action(panel, &user, &visit, session, inertia, headers, body).await
}

/// `GET|POST _alfakit/actions/modal`: the modal of an action.
async fn modal<U: HasPanelUser>(panel: &Arc<Panel<U>>, visit: &Visit, session: Session, body: Value) -> laravel::Result<Response> {
    let context = Context::open(body["token"].as_str(), &panel.id, &user_key(visit)).map_err(rejected)?;

    let query: HashMap<String, String> = body.as_object().map(|body| body.iter().filter_map(|(key, value)| value.as_str().map(|value| (key.clone(), value.to_owned()))).collect()).unwrap_or_default();

    if context.page == dashboard::PAGE {
        return dashboard::modal(panel, visit, &session, &query);
    }

    if body["component"].as_str().is_some_and(|component| component.starts_with("widget:")) {
        return Err(laravel::abort(404));
    }

    actions::modal(panel, visit, session, actions::Params::from_json(&body)).await
}

/// Flashes the action's toast and result, then redirects (or goes back).
fn finish(inertia: &Inertia, name: &str, outcome: ActionOutcome) -> Response {
    notify(inertia, name, &outcome);

    match outcome.redirect {
        Some(url) => Redirect::to(url).into_response(),
        None => inertia.back().into_response(),
    }
}

/// The form errors for the next page ([`actions::back_with_errors`]).
fn back_with_errors(session: &Session, inertia: &Inertia, errors: Map<String, Value>) -> Response {
    actions::back_with_errors(session, inertia, errors)
}

/// The toast and the action result the next page carries in its `flash` (the dashboard's
/// filter actions, the authentication pages).
fn notify(inertia: &Inertia, action: &str, outcome: &ActionOutcome) {
    if let Some(title) = &outcome.notification {
        let id = format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|time| time.as_nanos()).unwrap_or_default());

        inertia.flash("alfakitNotifications", json!([{ "id": id, "title": title, "status": "success", "icon": "circle-check", "iconColor": "success", "duration": 6000, "format": "alfakit" }]));
    }

    inertia.flash("alfakitAction", json!({ "name": action, "status": "success", "closeModal": true }));
}

/// `POST _alfakit/schema/validate`: validates the fields of one wizard step (`step` is the
/// Step's key) with the browser's state. Answers 204, or 422 with that step's errors.
async fn validate_step<U: HasPanelUser>(panel: &Arc<Panel<U>>, visit: &Visit, body: Value) -> laravel::Result<Response> {
    let context = Context::open(body["token"].as_str(), &panel.id, &user_key(visit)).map_err(rejected)?;
    let resource = top_level(panel, context.resource.as_deref().unwrap_or_default())?;
    let state = body["state"].as_object().cloned().unwrap_or_default();
    let step = body["step"].as_str().unwrap_or_default().to_owned();

    let scope = match context.page.as_str() {
        "create" => {
            let scope = scope_for(panel, visit).with_operation(Operation::Create).with_state(state.clone());
            authorize(resource.as_ref(), Ability::Create, &scope).await?;
            scope
        }
        "edit" => {
            let key = context.record.clone().or_abort(400)?;
            let record = resource.source().find(key, Vec::new()).await?.or_abort(404)?;
            let scope = scope_for(panel, visit).with_operation(Operation::Edit).with_record(record).with_state(state.clone());
            authorize(resource.as_ref(), Ability::Update, &scope).await?;
            scope
        }
        _ => return Err(laravel::abort(404)),
    };

    let form = resource.form(&scope);
    let schemas = crate::component::schemas(&form.components, &scope);
    let paths = step_state_paths(&schemas, &step).or_abort(404)?;
    let rules = form.fields_at(&scope).into_iter().filter(|(at, _)| paths.iter().any(|path| path == at)).map(|(at, field)| (at, field.rules(&scope))).collect();

    match crate::validation::validate_in(&scope.translator, &state, rules).await? {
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

/// `POST /{panel}/logout`: signs out, then to the sign-in page.
pub(crate) async fn logout<U: HasPanelUser>(panel: &Panel<U>, auth: Auth<U>) -> laravel::Result<Response> {
    auth.logout().await?;

    let login = panel.login_page_url().unwrap_or_else(|| "/".to_owned());

    Ok(Redirect::to(login).with_status(StatusCode::SEE_OTHER).into_response())
}
