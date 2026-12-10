//! What an action is shown and run for: the request's scope, the row's record, the arguments,
//! and the owner (the resource, table or relation manager it belongs to).

use std::sync::Arc;

use serde_json::{Map, Value};

use crate::forms::Form;
use crate::record::Record;
use crate::resource::Ability;
use crate::scope::Scope;
use crate::source::{BoxFuture, DataSource};

/// The context an action's settings are evaluated in.
#[derive(Clone)]
pub struct ActionContext {
    /// The request: panel, user, operation, the page's record.
    pub scope: Scope,
    /// The record the action is for: a table row, or the record of an edit or view page.
    pub record: Option<Record>,
    /// `arguments()` and the arguments the request sent.
    pub arguments: Map<String, Value>,
    /// The resource, table or relation manager the action belongs to.
    pub owner: Option<Arc<ActionOwner>>,
}

impl ActionContext {
    /// A context for a scope, without a record.
    pub fn new(scope: Scope) -> Self {
        Self { scope, record: None, arguments: Map::new(), owner: None }
    }

    #[must_use]
    /// The context for a record.
    pub fn with_record(mut self, record: Option<Record>) -> Self {
        self.record = record;
        self
    }

    #[must_use]
    /// The context in an owner (resource, table, relation manager).
    pub fn with_owner(mut self, owner: Option<Arc<ActionOwner>>) -> Self {
        self.owner = owner;
        self
    }

    #[must_use]
    /// The context with arguments.
    pub fn with_arguments(mut self, arguments: Map<String, Value>) -> Self {
        self.arguments = arguments;
        self
    }

    /// The record's title, as the owner names records (`Delete :label`).
    pub fn record_title(&self) -> Option<String> {
        let record = self.record.as_ref()?;

        Some(self.owner.as_ref().map_or_else(|| record.key_string(), |owner| owner.record_title(record)))
    }

    /// The owner's model label (`post`), or an empty string.
    pub fn model_label(&self) -> String {
        self.owner.as_ref().map(|owner| owner.model_label.clone()).unwrap_or_default()
    }
}

/// Builds the owner's form for a scope (the resource's or relation manager's form).
pub type OwnerForm = Arc<dyn Fn(&Scope) -> Form + Send + Sync>;
/// A URL of the owner's pages: `index`, `create`, `view`, `edit`, for a record or none.
pub type OwnerUrl = Arc<dyn Fn(&str, Option<&Record>) -> Option<String> + Send + Sync>;
/// Whether the user may do something, checked when an action runs.
pub type OwnerCan = Arc<dyn Fn(Ability, Scope) -> BoxFuture<'static, bool> + Send + Sync>;

/// A relationship a relation manager manages, for Associate/Dissociate/Attach/Detach (and
/// Create, which links the new record to the parent).
#[derive(Clone)]
pub struct Relationship {
    /// The relationship's name on the parent's data source (`comments`, `tags`).
    pub name: String,
    /// The parent record's key (the record of the page the relation manager is on).
    pub parent: Value,
    /// The parent's data source, which links and unlinks related records
    /// ([`DataSource::associate`], [`DataSource::attach`]…).
    pub parent_source: Arc<dyn DataSource>,
    /// `HasMany` (associate, dissociate) or `BelongsToMany` (attach, detach).
    pub kind: RelationshipKind,
    /// The records Associate/Attach offer (`value`, `label`), loaded by the relation manager.
    pub options: Vec<(Value, String)>,
}

impl Relationship {
    /// The parent's related records as a source scoped to the parent ([`DataSource::related`]).
    fn related(&self) -> laravel::Result<Arc<dyn DataSource>> {
        self.parent_source.related(&self.name, &self.parent).ok_or_else(|| laravel::abort(400))
    }

    /// Belongs-to-many: links records to the parent, with pivot values.
    pub async fn attach(&self, keys: Vec<Value>, pivot: serde_json::Map<String, Value>) -> laravel::Result<()> {
        let related = self.related()?;

        for key in keys {
            related.attach(key, pivot.clone()).await?;
        }

        Ok(())
    }

    /// Belongs-to-many: unlinks records from the parent.
    pub async fn detach(&self, keys: Vec<Value>) -> laravel::Result<()> {
        let related = self.related()?;

        for key in keys {
            related.detach(key).await?;
        }

        Ok(())
    }

    /// Has-many: points records at the parent.
    pub async fn associate(&self, keys: Vec<Value>) -> laravel::Result<()> {
        let related = self.related()?;

        for key in keys {
            related.associate(key).await?;
        }

        Ok(())
    }

    /// Has-many: unlinks the parent's records.
    pub async fn dissociate(&self, keys: Vec<Value>) -> laravel::Result<()> {
        let related = self.related()?;

        for key in keys {
            related.dissociate(key).await?;
        }

        Ok(())
    }
}

/// The kind of a relationship.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelationshipKind {
    /// Records whose foreign key points at the parent.
    HasMany,
    /// Records linked to the parent through a pivot table.
    BelongsToMany,
}

/// What an action belongs to: a resource's page or table, or a relation manager. Prebuilt
/// actions read their labels, URLs, form, data source and authorisation from it.
#[derive(Clone)]
pub struct ActionOwner {
    /// `post`
    pub model_label: String,
    /// `posts`
    pub plural_model_label: String,
    /// The attribute that names a record (`title`).
    pub record_title_attribute: Option<String>,
    /// Where the records come from.
    pub source: Arc<dyn DataSource>,
    /// The form of Create/Edit/View modals when the owner has no page for them.
    pub form: Option<OwnerForm>,
    /// The owner's page URLs (a resource has pages; a relation manager has none).
    pub url: Option<OwnerUrl>,
    /// Abilities known when the page is built (for showing actions).
    pub abilities: Vec<(Ability, bool)>,
    /// The async check run before an action runs.
    pub can: Option<OwnerCan>,
    /// The key of the page's own record (an edit or view page), so deleting it leaves the page.
    pub page_record: Option<Value>,
    /// The relationship of a relation manager.
    pub relationship: Option<Relationship>,
}

impl ActionOwner {
    /// An owner over a data source.
    pub fn new(model_label: impl Into<String>, plural_model_label: impl Into<String>, source: Arc<dyn DataSource>) -> Self {
        Self {
            model_label: model_label.into(),
            plural_model_label: plural_model_label.into(),
            record_title_attribute: None,
            source,
            form: None,
            url: None,
            abilities: Vec::new(),
            can: None,
            page_record: None,
            relationship: None,
        }
    }

    /// A record's title: its title attribute, or its key.
    pub fn record_title(&self, record: &Record) -> String {
        self.record_title_attribute.as_deref().and_then(|attribute| record.text(attribute)).unwrap_or_else(|| record.key_string())
    }

    /// Whether the user may, as known when the page was built (allowed when unknown).
    pub fn allows(&self, ability: Ability) -> bool {
        self.abilities.iter().find(|(known, _)| *known == ability).is_none_or(|(_, allowed)| *allowed)
    }

    /// The owner with `record`'s own answers to the record abilities (`View`, `Update`,
    /// `Delete`, `Restore`, `ForceDelete`, `Replicate`) ahead of the page's, from [`Self::can`]
    /// with the record in the scope, as PHP authorises a record action against its record.
    /// The owner itself without `can`.
    pub(crate) async fn for_record(self: &Arc<Self>, scope: &Scope, record: &Record, abilities: &[Ability]) -> Arc<Self> {
        let Some(can) = self.can.clone().filter(|_| !abilities.is_empty()) else { return self.clone() };
        let record_scope = scope.clone().with_record(record.clone());
        let mut known = Vec::with_capacity(abilities.len() + self.abilities.len());

        for ability in abilities {
            known.push((*ability, can(*ability, record_scope.clone()).await));
        }

        // The record's answers come first: `allows` reads the first it finds.
        known.extend(self.abilities.iter().copied());

        Arc::new(Self { abilities: known, ..Self::clone(self) })
    }

    /// A page URL of the owner.
    pub fn page_url(&self, page: &str, record: Option<&Record>) -> Option<String> {
        self.url.as_ref().and_then(|url| url(page, record))
    }
}
