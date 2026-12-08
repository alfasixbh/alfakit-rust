//! Relation managers: the has-many and belongs-to-many records of a resource's record, in a
//! table under its edit page, with their own create, edit, delete, attach and detach actions
//! (in modals). The relationship is declared on the resource's [`crate::TableSource`]
//! (`has_many`, `belongs_to_many`); the manager reads and writes it through
//! [`crate::DataSource::related`], so every record it touches belongs to the parent.
//!
//! ```ignore
//! fn relations(&self) -> Vec<RelationManager> {
//!     vec![RelationManager::make("comments").model_labels("comment", "comments")
//!         .form(|_| Form::new().schema(schema![Textarea::make("body").required()]))
//!         .table(|_| Table::new().columns(columns![TextColumn::make("body")])
//!             .header_actions(vec![relations::create_action("comment")])
//!             .record_actions(vec![relations::edit_action(), relations::delete_action()]))]
//! }
//! ```

mod source;

pub use source::{RelatedSource, Relation};

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::actions::{Action, ActionOutcome};
use crate::forms::Form;
use crate::record::Record;
use crate::scope::Scope;
use crate::source::DataSource;
use crate::support::headline;
use crate::tables::{Table, TableState};
use crate::widgets::table::{embedded_table, prefixed_query};

/// English UI strings of relation managers (translatable later).
pub(crate) mod text {
    pub const NEW: &str = "New";
    pub const CREATE: &str = "Create";
    pub const EDIT: &str = "Edit";
    pub const SAVE: &str = "Save";
    pub const DELETE: &str = "Delete";
    pub const ATTACH: &str = "Attach";
    pub const DETACH: &str = "Detach";
    pub const CANCEL: &str = "Cancel";
    pub const CREATED: &str = "Created";
    pub const SAVED: &str = "Saved";
    pub const DELETED: &str = "Deleted";
    pub const ATTACHED: &str = "Attached";
    pub const DETACHED: &str = "Detached";
}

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

    /// The attribute that names a related record in modal headings.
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

    /// The manager with its table of the parent's related records (`RelationManagerSchema`).
    pub async fn schema(&self, scope: &Scope, related: Arc<dyn DataSource>, query: &HashMap<String, String>) -> laravel::Result<Value> {
        let mut table = self.build_table(scope);
        let identifier = self.identifier();
        let state = TableState::from_query(&prefixed_query(query, &identifier));
        table.model_label.get_or_insert_with(|| self.model_label());
        table.plural_model_label.get_or_insert_with(|| self.plural_model_label());
        table.record_url.get_or_insert_with(|| Arc::new(|_: &Record| None));
        let block = table.render(scope, &state, related.as_ref()).await?;
        let mut table_schema = embedded_table(block, &identifier, Some(&self.title_text()));
        let header_actions: Vec<Value> = table.header_actions.iter().filter(|action| action.is_visible_for(None, scope)).map(|action| action.schema_for(None, scope)).collect();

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

/// Opens a modal with the manager's form and creates a related record (the parent's key set).
pub fn create_action(model_label: &str) -> Action {
    Action::make("create").label(format!("{} {model_label}", text::NEW)).color("primary").button().requires_confirmation().action(|call| {
        Box::pin(async move {
            call.source.create(call.data).await?;

            Ok(ActionOutcome::notify(text::CREATED))
        })
    })
}

/// Opens a modal with the manager's form filled from the record, and saves it.
pub fn edit_action() -> Action {
    Action::make("edit").label(text::EDIT).icon("pencil").color("primary").requires_confirmation().action(|call| {
        Box::pin(async move {
            let record = call.record.ok_or_else(|| laravel::abort(404))?;

            call.source.update(record.key, call.data).await?;

            Ok(ActionOutcome::notify(text::SAVED))
        })
    })
}

/// Deletes the related record after a confirmation.
pub fn delete_action() -> Action {
    Action::make("delete").label(text::DELETE).icon("trash-2").color("danger").requires_confirmation().action(|call| {
        Box::pin(async move {
            let record = call.record.ok_or_else(|| laravel::abort(404))?;

            call.source.delete(record.key).await?;

            Ok(ActionOutcome::notify(text::DELETED))
        })
    })
}

/// Belongs-to-many: a modal to pick a record (not attached yet) and link it.
pub fn attach_action() -> Action {
    Action::make("attach").label(text::ATTACH).icon("link").color("gray").button().requires_confirmation().action(|call| {
        Box::pin(async move {
            let mut data = call.data;
            let key = data.remove("recordId").filter(|key| !key.is_null()).ok_or_else(|| laravel::abort(422))?;

            call.source.attach(key, data).await?;

            Ok(ActionOutcome::notify(text::ATTACHED))
        })
    })
}

/// Belongs-to-many: unlinks the record after a confirmation (the record stays).
pub fn detach_action() -> Action {
    Action::make("detach").label(text::DETACH).icon("unlink").color("danger").requires_confirmation().action(|call| {
        Box::pin(async move {
            let record = call.record.ok_or_else(|| laravel::abort(404))?;

            call.source.detach(record.key).await?;

            Ok(ActionOutcome::notify(text::DETACHED))
        })
    })
}
