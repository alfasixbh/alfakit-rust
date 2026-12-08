//! Relation managers on a record's edit page: their block (lazy by default), the deferred and
//! polled props that bring their tables, and their actions and modals. The parent record
//! always comes from the page's token, and every related record is looked up through the
//! parent's related source, so another parent's record is not found.

use std::collections::HashMap;
use std::sync::Arc;

use laravel::axum::http::HeaderMap;
use laravel::http::{IntoResponse, Json, Response};
use laravel::inertia::{Inertia, Prop};
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::actions::{Action, ActionCall};
use crate::panel::{HasPanelUser, Panel};
use crate::record::Record;
use crate::relations::{self, RelationManager, text};
use crate::resource::{Ability, Resource};
use crate::scope::{Operation, PanelUser, Scope};
use crate::source::DataSource;
use crate::token::Context;
use crate::widgets::{LAZY_PROP, POLL_PROP, Render, poll_targets};

/// The component prefix of relation managers: `relationManager:comments`.
pub(super) const PREFIX: &str = "relationManager:";

type Extra = Vec<(&'static str, Prop)>;

fn related_source(resource: &dyn Resource, manager: &RelationManager, parent: &Record) -> laravel::Result<Arc<dyn DataSource>> {
    // A manager of an undeclared relationship is a programming error.
    resource.source().related(manager.relationship(), &parent.key).ok_or_else(|| laravel::abort(500))
}

/// Appends the relation managers block to an edit page's content; returns the props that load
/// lazy managers (`alfakitLazy`) and refresh polled ones (`alfakitPoll`).
pub(super) async fn blocks(resource: &Arc<dyn Resource>, scope: &Scope, record: &Record, headers: &HeaderMap, query: HashMap<String, String>, content: &mut Vec<Value>) -> laravel::Result<Extra> {
    let managers = resource.relations();

    if managers.is_empty() {
        return Ok(Extra::new());
    }

    let render = Render::for_request(headers);
    let mut schemas = Vec::with_capacity(managers.len());

    for manager in &managers {
        // A partial reload that does not ask for the page (the lazy load itself) skips the tables.
        let in_place = (render == Render::InPlace || !manager.is_lazy()) && super::dashboard::wants(headers, "page");

        schemas.push(if in_place {
            manager.schema(scope, related_source(resource.as_ref(), manager, record)?, &query).await?
        } else {
            manager.lazy_schema()
        });
    }

    content.push(relations::block(&schemas));

    let mut extra = Extra::new();
    let managers = Arc::new(managers);
    let query = Arc::new(query);

    // Also on partial reloads: the one that loads the lazy managers asks for this prop.
    if managers.iter().any(RelationManager::is_lazy) {
        let (managers, resource, scope, record, query) = (managers.clone(), resource.clone(), scope.clone(), record.clone(), query.clone());

        extra.push((
            LAZY_PROP,
            laravel::inertia::try_lazy(move || async move {
                let mut components = Map::new();

                for manager in managers.iter().filter(|manager| manager.is_lazy()) {
                    let related = related_source(resource.as_ref(), manager, &record)?;

                    components.insert(manager.component(), manager.schema(&scope, related, &query).await?);
                }

                Ok::<_, laravel::Error>(components)
            })
            .group(LAZY_PROP),
        ));
    }

    let targets = poll_targets(headers);

    if !targets.is_empty() {
        let (resource, scope, record) = (resource.clone(), scope.clone(), record.clone());

        extra.push((
            POLL_PROP,
            laravel::inertia::try_lazy(move || async move {
                let mut components = Map::new();

                for manager in managers.iter().filter(|manager| targets.contains(&manager.component())) {
                    let related = related_source(resource.as_ref(), manager, &record)?;

                    components.insert(manager.component(), manager.schema(&scope, related, &query).await?);
                }

                Ok::<_, laravel::Error>(components)
            })
            .optional(),
        ));
    }

    Ok(extra)
}

/// What an action or modal request of a manager resolves to.
struct Resolved {
    manager: RelationManager,
    related: Arc<dyn DataSource>,
    scope: Scope,
    action: Action,
    record: Option<Record>,
}

/// The manager, its parent (from the token), the action and its record (under the parent).
async fn resolve<U: HasPanelUser>(panel: &Arc<Panel<U>>, context: &Context, user: PanelUser, component: &str, name: &str, record: Option<Value>) -> laravel::Result<Resolved> {
    if context.page != "edit" {
        return Err(laravel::abort(404));
    }

    let resource = panel.find(context.resource.as_deref().unwrap_or_default()).or_abort(404)?.clone();
    let parent_key = context.record.clone().or_abort(404)?;
    let parent = resource.source().find(parent_key, Vec::new()).await?.or_abort(404)?;
    let scope = Scope::new(panel.id.as_str(), user).with_record(parent.clone());

    super::authorize(resource.as_ref(), Ability::Update, &scope).await?;

    let manager = resource.relations().into_iter().find(|manager| manager.component() == component).or_abort(404)?;
    let related = related_source(resource.as_ref(), &manager, &parent)?;
    let table = manager.build_table(&scope);

    let (action, record) = match record {
        Some(key) => {
            let record = related.find(key, Vec::new()).await?.or_abort(404)?;
            let action = table.record_actions.into_iter().find(|action| action.name() == name).or_abort(404)?;

            (action, Some(record))
        }
        None => (table.header_actions.into_iter().find(|action| action.name() == name).or_abort(404)?, None),
    };

    if !action.is_visible_for(record.as_ref(), &scope) {
        return Err(laravel::abort(403));
    }

    Ok(Resolved { manager, related, scope, action, record })
}

/// `POST _alfakit/actions` for `relationManager:…`: runs a header or row action of a manager.
pub(super) async fn action<U: HasPanelUser>(panel: &Arc<Panel<U>>, context: &Context, user: PanelUser, session: Session, inertia: Inertia, body: Value) -> laravel::Result<Response> {
    let component = body["component"].as_str().unwrap_or_default().to_owned();
    let name = body["action"].as_str().unwrap_or_default().to_owned();
    let record = body.get("record").cloned().filter(|key| !key.is_null());
    let resolved = resolve(panel, context, user, &component, &name, record).await?;
    let mut data = body["data"].as_object().cloned().unwrap_or_default();

    // The manager's form validates (and dehydrates) what create and edit save.
    if matches!(name.as_str(), "create" | "edit") {
        let operation = if resolved.record.is_some() { Operation::Edit } else { Operation::Create };
        let mut scope = resolved.scope.clone().with_operation(operation).with_state(data.clone());

        if let Some(record) = &resolved.record {
            scope = scope.with_record(record.clone());
        }

        data = match resolved.manager.build_form(&scope).validated(&data, &scope).await? {
            Ok(values) => values,
            Err(errors) => return Ok(super::back_with_errors(&session, &inertia, errors)),
        };
    }

    if name == "attach" && data.get("recordId").is_none_or(|key| key.is_null() || key == "") {
        let mut errors = Map::new();
        errors.insert("recordId".into(), json!(format!("The {} field is required.", resolved.manager.model_label())));

        return Ok(super::back_with_errors(&session, &inertia, errors));
    }

    let handler = resolved.action.handler().or_abort(404)?.clone();
    let outcome = handler(ActionCall { scope: resolved.scope, record: resolved.record, data, source: resolved.related }).await?;

    super::notify(&inertia, &name, &outcome);

    Ok(match outcome.redirect {
        Some(url) => laravel::http::Redirect::to(url).into_response(),
        None => inertia.back().into_response(),
    })
}

fn form_modal(name: &str, heading: String, submit: &str, color: &str, form: Value, record: Option<&Record>) -> Value {
    let mut modal = json!({
        "name": name,
        "heading": heading,
        "iconColor": color,
        "width": "2xl",
        "autofocus": true,
        "closeByClickingAway": true,
        "closeByEscaping": true,
        "closeButton": true,
        "submitLabel": submit,
        "cancelLabel": text::CANCEL,
        "submitColor": color,
        "form": form,
    });

    if let Some(record) = record {
        modal["record"] = record.key.clone();
    }

    modal
}

fn form_payload(block: &Value) -> Value {
    json!({ "components": block["components"], "state": block["state"], "columns": block["columns"] })
}

/// `GET _alfakit/actions/modal` for `relationManager:…`: the create and edit forms, the attach
/// select, or a confirmation.
pub(super) async fn modal<U: HasPanelUser>(panel: &Arc<Panel<U>>, context: &Context, user: PanelUser, query: &HashMap<String, String>) -> laravel::Result<Response> {
    let component = query.get("component").cloned().unwrap_or_default();
    let name = query.get("action").cloned().unwrap_or_default();
    let record = query.get("record").map(|key| json!(key));
    let resolved = resolve(panel, context, user, &component, &name, record).await?;
    let manager = &resolved.manager;

    let modal = match (name.as_str(), &resolved.record) {
        ("create", None) => {
            let scope = resolved.scope.clone().with_operation(Operation::Create);
            let form = manager.build_form(&scope);
            let block = form.block(&scope, "create", form.default_state(&scope), Vec::new());

            form_modal("create", format!("{} {}", text::CREATE, manager.model_label()), text::CREATE, "primary", form_payload(&block), None)
        }
        ("edit", Some(record)) => {
            let scope = resolved.scope.clone().with_operation(Operation::Edit).with_record(record.clone());
            let form = manager.build_form(&scope);
            let block = form.block(&scope, "edit", form.state_of(record, &scope), Vec::new());

            form_modal("edit", format!("{} {}", text::EDIT, manager.record_title(record)), text::SAVE, "primary", form_payload(&block), Some(record))
        }
        ("attach", None) => {
            let options: Vec<Value> = resolved
                .related
                .attachable(None, 50)
                .await?
                .into_iter()
                .map(|(value, label)| {
                    let value = match value {
                        Value::String(text) => text,
                        other => other.to_string(),
                    };

                    json!({ "value": value, "label": label })
                })
                .collect();
            let select = json!({
                "type": "Select", "key": "recordId", "label": crate::support::headline(&manager.model_label()), "options": options,
                "selectedLabels": [], "selectablePlaceholder": true, "name": "recordId", "statePath": "recordId", "required": true,
            });
            let form = json!({ "components": [select], "state": { "recordId": null }, "columns": { "default": 1, "lg": 2 } });

            form_modal("attach", format!("{} {}", text::ATTACH, manager.model_label()), text::ATTACH, "gray", form, None)
        }
        _ => {
            let title = resolved.record.as_ref().map(|record| manager.record_title(record));

            if resolved.action.modal_options().is_none() {
                return Err(laravel::abort(404));
            }

            resolved.action.modal_schema(resolved.record.as_ref(), title)
        }
    };

    Ok(Json(modal).into_response())
}
