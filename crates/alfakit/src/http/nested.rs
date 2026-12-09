//! Nested resources: a resource whose records belong to another resource's record, managed at
//! `/posts/{post}/comments` (list), `…/create` and `…/{record}/edit`. The parent comes from the
//! URL on pages and from the token on the endpoints; the records are read and written through
//! the parent's related source, so a record of another parent is not found.

use std::collections::HashMap;
use std::sync::Arc;

use laravel::http::{IntoResponse, Redirect, Response};
use laravel::inertia::Inertia;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::{ActionContext, ActionItem, ActionOutcome, ActionOwner, CreateAction, DeleteAction, EditAction, schemas};
use crate::panel::{HasPanelUser, Panel};
use crate::record::Record;
use crate::resource::{Ability, Resource};
use crate::scope::{Operation, PanelUser, Scope};
use crate::source::DataSource;
use crate::support::headline;
use crate::tables::TableState;
use crate::token::Context;

/// A nested resource under one parent record.
struct Nested {
    parent: Arc<dyn Resource>,
    parent_record: Record,
    resource: Arc<dyn Resource>,
    source: Arc<dyn DataSource>,
    /// `/admin/posts/1/comments`
    base: String,
}

impl Nested {
    fn edit_url(&self, record: &Record) -> String {
        format!("{}/{}/edit", self.base, record.key_string())
    }

    fn parent_title(&self) -> String {
        super::record_title(self.parent.as_ref(), &self.parent_record)
    }

    /// Parent list, parent record, this resource's list.
    fn breadcrumbs<U: HasPanelUser>(&self, panel: &Panel<U>) -> Vec<Value> {
        vec![
            json!({ "label": headline(self.parent.plural_model_label()), "url": panel.url(self.parent.slug()) }),
            json!({ "label": self.parent_title(), "url": panel.url(&format!("{}/{}/edit", self.parent.slug(), self.parent_record.key_string())) }),
            json!({ "label": headline(self.resource.plural_model_label()), "url": self.base }),
        ]
    }

    /// The table's row actions: the resource's own, or Edit (its nested page) and Delete.
    fn row_actions(&self, table: &crate::tables::Table) -> Vec<ActionItem> {
        if !table.record_actions.is_empty() {
            return table.record_actions.clone();
        }

        vec![EditAction::make().into(), DeleteAction::make().into()]
    }

    /// The owner of the nested resource's actions: its labels, form, nested page URLs and
    /// authorisation, over the parent's related records.
    async fn owner(&self, scope: &Scope) -> Arc<ActionOwner> {
        let resource = self.resource.clone();
        let mut owner = ActionOwner::new(resource.model_label(), resource.plural_model_label(), self.source.clone());
        let base = self.base.clone();
        let (form_resource, can_resource) = (resource.clone(), resource.clone());

        owner.record_title_attribute = resource.record_title_attribute().map(str::to_owned);
        owner.form = Some(Arc::new(move |scope: &Scope| form_resource.form(scope)));
        owner.url = Some(Arc::new(move |page: &str, record: Option<&Record>| match (page, record) {
            ("index", _) => Some(base.clone()),
            ("create", _) => Some(format!("{base}/create")),
            ("edit", Some(record)) => Some(format!("{base}/{}/edit", record.key_string())),
            _ => None,
        }));
        owner.can = Some(Arc::new(move |ability: Ability, scope: Scope| {
            let resource = can_resource.clone();
            Box::pin(async move { resource.can(ability, &scope).await })
        }));

        for ability in [Ability::ViewAny, Ability::Create, Ability::Delete, Ability::Restore, Ability::ForceDelete] {
            owner.abilities.push((ability, resource.can(ability, scope).await));
        }

        Arc::new(owner)
    }
}

/// The nested resource `child` under `parent`'s record `key`; 404 when the parent record or the
/// nesting does not exist, 403 when the user may not view the parent.
async fn resolve<U: HasPanelUser>(panel: &Arc<Panel<U>>, user: &PanelUser, parent: &str, key: Value, child: &str) -> laravel::Result<Nested> {
    let resource = panel.find(child).or_abort(404)?.clone();
    let nesting = resource.parent().filter(|nesting| nesting.resource == parent).or_abort(404)?;
    let parent = panel.find(parent).or_abort(404)?.clone();
    let parent_record = parent.source().find(key, Vec::new()).await?.or_abort(404)?;
    let scope = Scope::new(panel.id.as_str(), user.clone()).with_record(parent_record.clone());

    super::authorize(parent.as_ref(), Ability::View, &scope).await?;

    // A nesting through an undeclared relationship is a programming error.
    let source = parent.source().related(&nesting.relationship, &parent_record.key).ok_or_else(|| laravel::abort(500))?;
    let base = panel.url(&format!("{}/{}/{}", parent.slug(), parent_record.key_string(), resource.slug()));

    Ok(Nested { parent, parent_record, resource, source, base })
}

fn token<U: HasPanelUser>(panel: &Panel<U>, nested: &Nested, page: &str, record: Option<Value>, user: &PanelUser) -> laravel::Result<String> {
    Context::new(&panel.id, Some(nested.resource.slug()), page, record, user.key.clone()).with_parent(json!([nested.parent.slug(), nested.parent_record.key])).seal()
}

/// `GET /{parent}/{key}/{child}`: the parent record's child records.
pub(super) async fn list<U: HasPanelUser>(panel: &Arc<Panel<U>>, session: Session, user: PanelUser, (parent, key, child): (String, String, String), query: HashMap<String, String>) -> laravel::Result<Response> {
    let nested = resolve(panel, &user, &parent, json!(key), &child).await?;
    let scope = Scope::new(panel.id.as_str(), user.clone());

    super::authorize(nested.resource.as_ref(), Ability::ViewAny, &scope).await?;

    let owner = nested.owner(&scope).await;
    let mut table = nested.resource.table(&scope).with_action_owner(Some(owner.clone()));
    table.record_actions = nested.row_actions(&table);

    let plural = nested.resource.plural_model_label().to_owned();
    table.model_label.get_or_insert_with(|| nested.resource.model_label().to_owned());
    table.plural_model_label.get_or_insert_with(|| plural.clone());

    if table.record_url.is_none() {
        let base = nested.base.clone();
        table.record_url = Some(Arc::new(move |record: &Record| Some(format!("{base}/{}/edit", record.key_string()))));
    }

    let state = TableState::from_query(&query);
    let mut block = table.render(&scope, &state, nested.source.as_ref()).await?;

    if let Value::Object(object) = &mut block {
        object.insert("key".into(), json!("table"));
        object.insert("component".into(), json!("table"));
    }
    let header_actions = if table.header_actions.is_empty() { vec![CreateAction::make().into()] } else { table.header_actions.clone() };
    let header_actions = schemas(&header_actions, &ActionContext::new(scope.clone()).with_owner(Some(owner)));
    let mut breadcrumbs = nested.breadcrumbs(panel);
    breadcrumbs.push(json!({ "label": "List" }));

    let title = headline(&plural);
    let page = json!({
        "class": format!("{}/{}/list", parent, child),
        "layout": "app",
        "title": title,
        "heading": title,
        "breadcrumbs": breadcrumbs,
        "headerActions": header_actions,
        "content": [block],
        "token": token(panel, &nested, "list", None, &user)?,
    });

    super::render(panel, &session, &user, &super::request_url(&nested.base, &query), page).await
}

/// `GET /{parent}/{key}/{child}/create`
pub(super) async fn create<U: HasPanelUser>(panel: &Arc<Panel<U>>, session: Session, user: PanelUser, (parent, key, child): (String, String, String)) -> laravel::Result<Response> {
    let nested = resolve(panel, &user, &parent, json!(key), &child).await?;
    let scope = Scope::new(panel.id.as_str(), user.clone()).with_operation(Operation::Create);

    super::authorize(nested.resource.as_ref(), Ability::Create, &scope).await?;

    let form = nested.resource.form(&scope);
    let state = form.default_state(&scope);
    let title = format!("Create {}", nested.resource.model_label());
    let mut breadcrumbs = nested.breadcrumbs(panel);
    breadcrumbs.push(json!({ "label": "Create" }));

    let page = json!({
        "class": format!("{}/{}/create", parent, child),
        "layout": "app",
        "title": title,
        "heading": title,
        "breadcrumbs": breadcrumbs,
        "content": [form.block(&scope, "create", state, super::form_actions("create", "Create", &nested.base))],
        "token": token(panel, &nested, "create", None, &user)?,
    });

    super::render(panel, &session, &user, &format!("{}/create", nested.base), page).await
}

/// `GET /{parent}/{key}/{child}/{record}/edit`: 404 for a record of another parent.
pub(super) async fn edit<U: HasPanelUser>(panel: &Arc<Panel<U>>, session: Session, user: PanelUser, (parent, key, child, record): (String, String, String, String)) -> laravel::Result<Response> {
    let nested = resolve(panel, &user, &parent, json!(key), &child).await?;
    let record = nested.source.find(json!(record), Vec::new()).await?.or_abort(404)?;
    let scope = Scope::new(panel.id.as_str(), user.clone()).with_operation(Operation::Edit).with_record(record.clone());

    super::authorize(nested.resource.as_ref(), Ability::Update, &scope).await?;

    let form = nested.resource.form(&scope);
    let state = form.state_of(&record, &scope);
    let name = super::record_title(nested.resource.as_ref(), &record);
    let title = format!("Edit {name}");
    let mut breadcrumbs = nested.breadcrumbs(panel);
    breadcrumbs.push(json!({ "label": name }));
    breadcrumbs.push(json!({ "label": "Edit" }));

    let page = json!({
        "class": format!("{}/{}/edit", parent, child),
        "layout": "app",
        "title": title,
        "heading": title,
        "breadcrumbs": breadcrumbs,
        "content": [form.block(&scope, "edit", state, super::form_actions("save", "Save changes", &nested.base))],
        "token": token(panel, &nested, "edit", Some(record.key.clone()), &user)?,
        "record": record.key,
    });

    super::render(panel, &session, &user, &nested.edit_url(&record), page).await
}

/// The nesting a token names: `[parent slug, parent key]`.
async fn from_context<U: HasPanelUser>(panel: &Arc<Panel<U>>, context: &Context, user: &PanelUser) -> laravel::Result<Nested> {
    let parent = context.parent.as_ref().and_then(Value::as_array).or_abort(400)?;
    let slug = parent.first().and_then(Value::as_str).or_abort(400)?;
    let key = parent.get(1).cloned().or_abort(400)?;

    resolve(panel, user, slug, key, context.resource.as_deref().unwrap_or_default()).await
}

/// `POST _alfakit/actions` on a nested resource's page.
pub(super) async fn action<U: HasPanelUser>(panel: &Arc<Panel<U>>, context: &Context, user: PanelUser, session: Session, inertia: Inertia, body: Value) -> laravel::Result<Response> {
    let nested = from_context(panel, context, &user).await?;
    let name = body["action"].as_str().unwrap_or_default().to_owned();
    let data = body["data"].as_object().cloned().unwrap_or_default();
    let scope = Scope::new(panel.id.as_str(), user.clone());

    let outcome = match (context.page.as_str(), name.as_str()) {
        ("create", "create") => {
            let scope = scope.with_operation(Operation::Create).with_state(data.clone());

            super::authorize(nested.resource.as_ref(), Ability::Create, &scope).await?;

            let values = match nested.resource.form(&scope).validated(&data, &scope).await? {
                Ok(values) => values,
                Err(errors) => return Ok(super::actions::back_with_errors(&session, &inertia, errors)),
            };
            let key = nested.source.create(values).await?;
            let record = Record::new(key, serde_json::Map::new());

            ActionOutcome::notify("Created").redirect(nested.edit_url(&record))
        }
        ("edit", "save") => {
            let key = context.record.clone().or_abort(400)?;
            let record = nested.source.find(key.clone(), Vec::new()).await?.or_abort(404)?;
            let scope = scope.with_operation(Operation::Edit).with_record(record).with_state(data.clone());

            super::authorize(nested.resource.as_ref(), Ability::Update, &scope).await?;

            let values = match nested.resource.form(&scope).validated(&data, &scope).await? {
                Ok(values) => values,
                Err(errors) => return Ok(super::actions::back_with_errors(&session, &inertia, errors)),
            };

            nested.source.update(key, values).await?;

            ActionOutcome::notify("Saved")
        }
        _ => return Err(laravel::abort(404)),
    };

    super::notify(&inertia, &name, &outcome);

    Ok(match outcome.redirect {
        Some(url) => Redirect::to(url).into_response(),
        None => inertia.back().into_response(),
    })
}

/// Whether an action request is a nested create or edit page's own form button.
pub(super) fn is_page_form(context: &Context, body: &Value) -> bool {
    body["component"].as_str().is_none_or(|component| component.is_empty() || component == "page")
        && matches!((context.page.as_str(), body["action"].as_str().unwrap_or_default()), ("create", "create") | ("edit", "save"))
}

/// The nested list's table of an action request: its row (Edit, Delete) and header actions,
/// owned by the nested resource, over the parent's related records.
pub(super) async fn locate<U: HasPanelUser>(panel: &Arc<Panel<U>>, context: &Context, user: &PanelUser) -> laravel::Result<super::relation_managers::Located> {
    if context.page != "list" {
        return Err(laravel::abort(404));
    }

    let nested = from_context(panel, context, user).await?;
    let scope = super::scope_for(panel, user.clone());
    let owner = nested.owner(&scope).await;
    let mut table = nested.resource.table(&scope).with_action_owner(Some(owner.clone()));
    table.record_actions = nested.row_actions(&table);

    if table.header_actions.is_empty() {
        table.header_actions = vec![CreateAction::make().into()];
    }

    Ok(super::relation_managers::Located { table, related: nested.source, scope, owner })
}
