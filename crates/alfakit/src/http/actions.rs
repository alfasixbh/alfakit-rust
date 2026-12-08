//! The action endpoints: `POST _alfakit/actions` runs an action, `GET _alfakit/actions/modal`
//! describes its modal.

use std::collections::HashMap;
use std::sync::Arc;

use laravel::http::{IntoResponse, Json, Redirect, Response};
use laravel::inertia::Inertia;
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use super::{authorize, edit_url, record_title, row_actions, scope_for};
use crate::actions::{ActionCall, ActionOutcome};
use crate::panel::{HasPanelUser, Panel};
use crate::resource::Ability;
use crate::scope::{Operation, PanelUser};
use crate::token::Context;

// ---------------------------------------------------------------- internal endpoints

fn rejected(rejection: crate::token::Rejection) -> laravel::Error {
    laravel::abort(rejection.status())
}

/// `POST _alfakit/actions`: runs a form or row action, as an Inertia visit.
pub(super) async fn action<U: HasPanelUser>(panel: &Arc<Panel<U>>, user: PanelUser, session: Session, inertia: Inertia, body: Value) -> laravel::Result<Response> {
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
pub(super) const ERRORS_KEY: &str = "alfakit.errors";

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
pub(super) async fn modal<U: HasPanelUser>(panel: &Arc<Panel<U>>, user: PanelUser, query: HashMap<String, String>) -> laravel::Result<Response> {
    let context = Context::open(query.get("token").map(String::as_str), &panel.id, &user.key).map_err(rejected)?;
    let resource = panel.find(context.resource.as_deref().unwrap_or_default()).or_abort(404)?.clone();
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

