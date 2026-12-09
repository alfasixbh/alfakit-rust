//! Relation managers on a record's edit page: their block (lazy by default), the deferred and
//! polled props that bring their tables, and their actions and modals. The parent record
//! always comes from the page's token, and every related record is looked up through the
//! parent's related source, so another parent's record is not found.

use std::collections::HashMap;
use std::sync::Arc;

use laravel::axum::http::HeaderMap;
use laravel::inertia::Prop;
use laravel::prelude::*;
use serde_json::{Map, Value};

use crate::actions::ActionOwner;
use crate::panel::{HasPanelUser, Panel};
use crate::record::Record;
use crate::relations::{self, RelationManager};
use crate::resource::{Ability, Resource};
use crate::scope::{PanelUser, Scope};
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

/// A manager's schema, its actions owned by the manager (and its relationship to `parent`).
async fn manager_schema(resource: &Arc<dyn Resource>, manager: &RelationManager, scope: &Scope, parent: &Record, query: &HashMap<String, String>) -> laravel::Result<Value> {
    let related = related_source(resource.as_ref(), manager, parent)?;
    let owner = manager.owner(&resource.source(), parent, related.clone()).await?;

    manager.schema_with_owner(scope, related, owner, query).await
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
            manager_schema(resource, manager, scope, record, &query).await?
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
                    components.insert(manager.component(), manager_schema(&resource, manager, &scope, &record, &query).await?);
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
                    components.insert(manager.component(), manager_schema(&resource, manager, &scope, &record, &query).await?);
                }

                Ok::<_, laravel::Error>(components)
            })
            .optional(),
        ));
    }

    Ok(extra)
}

/// The manager a request's component names, under the token's parent record: its table (with
/// the owner of its actions), its related records and the request's scope.
pub(super) struct Located {
    pub table: crate::tables::Table,
    pub related: Arc<dyn DataSource>,
    pub scope: Scope,
    pub owner: Arc<ActionOwner>,
}

/// Finds the manager of an action request (`relationManager:comments`) on the token's edit page.
pub(super) async fn locate<U: HasPanelUser>(panel: &Arc<Panel<U>>, context: &Context, user: &PanelUser, component: &str) -> laravel::Result<Located> {
    if context.page != "edit" {
        return Err(laravel::abort(404));
    }

    let resource = super::top_level(panel, context.resource.as_deref().unwrap_or_default())?;
    let parent_key = context.record.clone().or_abort(404)?;
    let parent = resource.source().find(parent_key, Vec::new()).await?.or_abort(404)?;
    let scope = super::scope_for(panel, user.clone()).with_record(parent.clone());

    super::authorize(resource.as_ref(), Ability::Update, &scope).await?;

    let manager = resource.relations().into_iter().find(|manager| manager.component() == component).or_abort(404)?;
    let related = related_source(resource.as_ref(), &manager, &parent)?;
    let owner = manager.owner(&resource.source(), &parent, related.clone()).await?;
    let table = manager.build_table(&scope).with_action_owner(Some(owner.clone()));

    Ok(Located { table, related, scope, owner })
}
