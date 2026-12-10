//! Relation managers: the has-many and belongs-to-many records of a resource's record, in a
//! table under its edit page, with their own create, edit, delete, attach and detach actions
//! (in modals). The relationship is declared on the resource's [`crate::TableSource`]
//! (`has_many`, `belongs_to_many`); the manager reads and writes it through
//! [`crate::DataSource::related`], so every record it touches belongs to the parent.
//!
//! ```
//! # use alfakit::prelude::*;
//! # use alfakit::relations;
//! fn relations() -> Vec<RelationManager> {
//!     vec![RelationManager::make("comments").model_labels("comment", "comments")
//!         .form(|_| Form::new().schema(schema![Textarea::make("body").required()]))
//!         .table(|_| Table::new().columns(columns![TextColumn::make("body")])
//!             .header_actions(vec![relations::create_action("comment")])
//!             .record_actions(vec![relations::edit_action(), relations::delete_action()]))]
//! }
//! ```

mod source;

pub(crate) use source::NestedSource;
pub use source::{RelatedSource, Relation};

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::actions::{Action, ActionOwner, AttachAction, CreateAction, DeleteAction, DetachAction, EditAction, Relationship, RelationshipKind, schemas};
use crate::forms::Form;
use crate::record::Record;
use crate::scope::Scope;
use crate::source::DataSource;
use crate::support::headline;
use crate::tables::{Table, TableState};
use crate::widgets::table::{embedded_table, prefixed_query};

type FormBuilder = Arc<dyn Fn(&Scope) -> Form + Send + Sync>;
type TableBuilder = Arc<dyn Fn(&Scope) -> Table + Send + Sync>;

/// A table of a record's related records under its edit page.
#[derive(Clone)]
pub struct RelationManager {
    relationship: String,
    title: Option<String>,
    model_label: Option<String>,
    plural_model_label: Option<String>,
    record_title_attribute: Option<String>,
    lazy: bool,
    form: Option<FormBuilder>,
    table: Option<TableBuilder>,
}

impl RelationManager {
    /// A manager of the relationship named `relationship` on the resource's source.
    pub fn make(relationship: impl Into<String>) -> Self {
        Self { relationship: relationship.into(), title: None, model_label: None, plural_model_label: None, record_title_attribute: None, lazy: true, form: None, table: None }
    }

    /// The tab and table heading (default: the relationship, headlined).
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// `comment` and `comments`.
    #[must_use]
    pub fn model_labels(mut self, singular: impl Into<String>, plural: impl Into<String>) -> Self {
        self.model_label = Some(singular.into());
        self.plural_model_label = Some(plural.into());
        self
    }

    /// The attribute that names a related record in modal headings and in Associate's select
    /// (a column of the related table).
    #[must_use]
    pub fn record_title_attribute(mut self, attribute: impl Into<String>) -> Self {
        self.record_title_attribute = Some(attribute.into());
        self
    }

    /// Lazy managers (the default) load right after the page.
    #[must_use]
    pub fn lazy(mut self, lazy: bool) -> Self {
        self.lazy = lazy;
        self
    }

    /// The form of the create and edit modals, built per request.
    #[must_use]
    pub fn form(mut self, form: impl Fn(&Scope) -> Form + Send + Sync + 'static) -> Self {
        self.form = Some(Arc::new(form));
        self
    }

    /// The table, built per request; its header and record actions are the manager's.
    #[must_use]
    pub fn table(mut self, table: impl Fn(&Scope) -> Table + Send + Sync + 'static) -> Self {
        self.table = Some(Arc::new(table));
        self
    }

    /// The relationship's name on the parent's source.
    pub fn relationship(&self) -> &str {
        &self.relationship
    }

    /// Whether the manager loads right after the page.
    pub fn is_lazy(&self) -> bool {
        self.lazy
    }

    /// `relationManager:comments`: the component the renderer and the endpoints name.
    pub fn component(&self) -> String {
        format!("relationManager:{}", self.relationship)
    }

    /// The table's query-string prefix: `comments-relation-manager_page=2`.
    pub fn identifier(&self) -> String {
        format!("{}-relation-manager", self.relationship)
    }

    /// The tab and table heading.
    pub fn title_text(&self) -> String {
        self.title.clone().unwrap_or_else(|| headline(&self.relationship))
    }

    /// The related record's name: `comment`.
    pub fn model_label(&self) -> String {
        self.model_label.clone().unwrap_or_else(|| self.relationship.trim_end_matches('s').to_owned())
    }

    /// The related records' name: `comments`.
    pub fn plural_model_label(&self) -> String {
        self.plural_model_label.clone().unwrap_or_else(|| self.relationship.clone())
    }

    /// The create and edit modals' form for this request.
    pub fn build_form(&self, scope: &Scope) -> Form {
        self.form.as_ref().map_or_else(Form::new, |build| build(scope))
    }

    /// The table for this request.
    pub fn build_table(&self, scope: &Scope) -> Table {
        self.table.as_ref().map_or_else(Table::new, |build| build(scope))
    }

    /// A related record's name in headings.
    pub fn record_title(&self, record: &Record) -> String {
        self.record_title_attribute.as_deref().and_then(|attribute| record.text(attribute)).unwrap_or_else(|| record.key_string())
    }

    /// The stand-in of a lazy manager until its schema arrives.
    pub fn lazy_schema(&self) -> Value {
        let key = self.component();

        json!({ "type": "RelationManager", "key": key, "component": key, "title": self.title_text(), "lazy": true })
    }

    /// The owner of the manager's actions: its labels, form and related records, and the
    /// relationship (to the parent record, through the parent's data source) that Create,
    /// Attach, Detach, Associate and Dissociate link and unlink.
    pub async fn owner(&self, parent_source: &Arc<dyn DataSource>, parent: &Record, related: Arc<dyn DataSource>) -> laravel::Result<Arc<ActionOwner>> {
        let mut owner = self.base_owner(related.clone());

        if let Some(kind) = parent_source.relationship_kind(&self.relationship) {
            // The records Attach and Associate offer (not linked yet), at most 50 as PHP's selects.
            let options = match kind {
                RelationshipKind::BelongsToMany => related.attachable(None, 50).await?,
                RelationshipKind::HasMany => match related.associable(self.record_title_attribute.clone(), None, 50).await {
                    Ok(options) => options,
                    // A title attribute that is not a column of the related table: by key.
                    Err(_) if self.record_title_attribute.is_some() => related.associable(None, None, 50).await?,
                    Err(error) => return Err(error),
                },
            };

            owner.relationship = Some(Relationship { name: self.relationship.clone(), parent: parent.key.clone(), parent_source: parent_source.clone(), kind, options });
        }

        Ok(Arc::new(owner))
    }

    /// The owner without a relationship: labels, form and related records.
    fn base_owner(&self, related: Arc<dyn DataSource>) -> ActionOwner {
        let mut owner = ActionOwner::new(self.model_label(), self.plural_model_label(), related);
        let manager = self.clone();

        owner.record_title_attribute = self.record_title_attribute.clone();
        owner.form = Some(Arc::new(move |scope: &Scope| manager.build_form(scope)));
        owner
    }

    /// The manager with its table of the parent's related records (`RelationManagerSchema`).
    pub async fn schema(&self, scope: &Scope, related: Arc<dyn DataSource>, query: &HashMap<String, String>) -> laravel::Result<Value> {
        let owner = Arc::new(self.base_owner(related.clone()));

        self.schema_with_owner(scope, related, owner, query).await
    }

    /// [`Self::schema`] with the owner of its actions ([`Self::owner`]).
    pub async fn schema_with_owner(&self, scope: &Scope, related: Arc<dyn DataSource>, owner: Arc<ActionOwner>, query: &HashMap<String, String>) -> laravel::Result<Value> {
        let mut table = self.build_table(scope).with_action_owner(Some(owner));
        let identifier = self.identifier();
        let state = TableState::from_query(&prefixed_query(query, &identifier));
        table.model_label.get_or_insert_with(|| self.model_label());
        table.plural_model_label.get_or_insert_with(|| self.plural_model_label());
        table.record_url.get_or_insert_with(|| Arc::new(|_: &Record| None));
        let block = table.render(scope, &state, related.as_ref()).await?;
        let mut table_schema = embedded_table(block, &identifier, Some(&self.title_text()));
        let header_actions: Vec<Value> = schemas(&table.header_actions, &table.action_context(scope, None));

        if !header_actions.is_empty()
            && let Value::Object(object) = &mut table_schema
        {
            // After the columns, where PHP sends them.
            let mut ordered = Map::new();

            for (key, value) in std::mem::take(object) {
                let after = key == "filtersLayout";
                ordered.insert(key, value);

                if after {
                    ordered.insert("headerActions".into(), Value::Array(header_actions.clone()));
                }
            }

            ordered.entry("headerActions").or_insert_with(|| Value::Array(header_actions.clone()));
            *object = ordered;
        }

        let key = self.component();

        Ok(json!({ "type": "RelationManager", "key": key, "component": key, "title": self.title_text(), "table": table_schema }))
    }
}

/// The relation managers block of an edit page (`RelationManagersBlock`).
pub fn block(managers: &[Value]) -> Value {
    json!({ "type": "RelationManagers", "key": "relationManagers", "managers": managers })
}

/// Opens a modal with the manager's form and creates a related record, linked to the parent
/// ([`CreateAction`]).
pub fn create_action(model_label: &str) -> Action {
    let _ = model_label;

    CreateAction::make()
}

/// Opens a modal with the manager's form filled from the record, and saves it ([`EditAction`]).
pub fn edit_action() -> Action {
    EditAction::make()
}

/// Deletes the related record after a confirmation ([`DeleteAction`]).
pub fn delete_action() -> Action {
    DeleteAction::make()
}

/// Belongs-to-many: a modal to pick a record (not attached yet) and link it ([`AttachAction`]).
pub fn attach_action() -> Action {
    AttachAction::make()
}

/// Belongs-to-many: unlinks the record after a confirmation, the record stays ([`DetachAction`]).
pub fn detach_action() -> Action {
    DetachAction::make()
}
