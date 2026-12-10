//! Panel-wide endpoints: the language switch, global search and the command palette.

use std::collections::HashMap;
use std::sync::Arc;

use laravel::axum::Extension;
use laravel::axum::extract::Query as RawQuery;
use laravel::http::{IntoResponse, Json, Response};
use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::validation::Rule;
use serde_json::{Map, Value, json};

use super::back_with_errors;
use crate::localization::SESSION_KEY;
use crate::panel::{HasPanelUser, Panel, Visit};
use crate::resource::Ability;
use crate::source::{Constraint, ListQuery};
use crate::support::headline;
use crate::validation::FieldRules;

/// Routes for guests and users.
pub(super) fn guest_routes<U: HasPanelUser>(route: &mut Router, panel: &Arc<Panel<U>>) {
    let p = panel.clone();
    route.post("/_alfakit/locale", move |Extension(visit): Extension<Visit>, session: Session, inertia: Inertia, Json(body): Json<Value>| {
        let p = p.clone();
        async move { switch_locale(&p, &visit, session, inertia, body).await }
    });
}

/// Routes for signed-in users.
pub(super) fn routes<U: HasPanelUser>(route: &mut Router, panel: &Arc<Panel<U>>) {
    if !panel.global_search {
        return;
    }

    let p = panel.clone();
    route.get("/_alfakit/global-search", move |Extension(visit): Extension<Visit>, RawQuery(query): RawQuery<HashMap<String, String>>| {
        let p = p.clone();
        async move { global_search(&p, &visit, query.get("search").map(String::as_str).unwrap_or_default()).await }
    });

    let p = panel.clone();
    route.get("/_alfakit/command-palette", move |Extension(visit): Extension<Visit>| {
        let p = p.clone();
        async move { command_palette(&p, &visit).await }
    });
}

/// `POST _alfakit/locale` `{locale}`: keeps the picked language in the session, then back.
async fn switch_locale<U: HasPanelUser>(panel: &Panel<U>, visit: &Visit, session: Session, inertia: Inertia, body: Value) -> laravel::Result<Response> {
    let codes: Vec<String> = panel.localization().locales().iter().map(|locale| locale.code().to_owned()).collect();
    let data = body.as_object().cloned().unwrap_or_default();
    let mut field = FieldRules::new();
    field.rules = vec![Rule::required(), Rule::string(), Rule::one_of(codes)];

    if let Err(errors) = crate::validation::validate_in(&visit.translator(), &data, vec![("locale".to_owned(), field)]).await? {
        return Ok(back_with_errors(&session, &inertia, errors));
    }

    session.put(SESSION_KEY, data.get("locale").and_then(Value::as_str).unwrap_or_default());

    Ok(inertia.back().into_response())
}

/// `GET _alfakit/global-search?search=`: matching records of every searchable resource the
/// user may see, grouped by resource. Only the resources' declared attributes reach SQL.
async fn global_search<U: HasPanelUser>(panel: &Panel<U>, visit: &Visit, search: &str) -> laravel::Result<Response> {
    let search = search.trim();
    let mut groups = Vec::new();

    if search.is_empty() || !panel.has_global_search() {
        return Ok(Json(json!({ "groups": groups })).into_response());
    }

    let scope = panel.scope(visit);

    for resource in &panel.resources {
        let attributes = resource.globally_searchable_attributes();

        if attributes.is_empty() || !resource.can(Ability::ViewAny, &scope).await {
            continue;
        }

        let query = ListQuery { constraints: vec![Constraint::Search(attributes, search.to_owned())], page: 1, per_page: resource.global_search_results_limit(), ..ListQuery::default() };
        let page = resource.source().list(query).await?;
        let mut results = Vec::new();

        for record in page.records {
            let record_scope = scope.clone().with_record(record.clone());

            if !resource.can(Ability::Update, &record_scope).await {
                continue;
            }

            let title = resource.record_title_attribute().and_then(|attribute| record.text(attribute)).unwrap_or_else(|| record.key_string());
            results.push(json!({ "title": title, "url": panel.url(&format!("{}/{}/edit", resource.slug(), record.key_string())) }));
        }

        if !results.is_empty() {
            groups.push(json!({ "label": headline(resource.plural_model_label()), "results": results }));
        }
    }

    Ok(Json(json!({ "groups": groups })).into_response())
}

/// `GET _alfakit/command-palette`: "New …" links of the resources the user may create in.
async fn command_palette<U: HasPanelUser>(panel: &Panel<U>, visit: &Visit) -> laravel::Result<Response> {
    let scope = panel.scope(visit);
    let mut create = Vec::new();

    if panel.command_palette != Some(false) {
        for resource in &panel.resources {
            if !resource.can(Ability::Create, &scope).await {
                continue;
            }

            let mut link = Map::new();
            link.insert("label".into(), json!(scope.t_with("panel.command_palette.create", &[("label", resource.model_label())])));
            link.insert("url".into(), json!(panel.url(&format!("{}/create", resource.slug()))));
            link.insert("icon".into(), json!(resource.navigation_icon()));
            link.insert("keywords".into(), json!([resource.slug()]));
            create.push(Value::Object(link));
        }
    }

    Ok(Json(json!({ "create": create, "recent": [] })).into_response())
}
