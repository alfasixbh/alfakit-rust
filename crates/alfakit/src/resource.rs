//! Resources: a table of records managed from the panel, with a list page (its table) and
//! create and edit pages (its form) and, with an infolist, a view page.

use std::sync::Arc;

use crate::forms::Form;
use crate::infolists::Infolist;
use crate::scope::Scope;
use crate::source::{BoxFuture, DataSource};
use crate::tables::Table;

/// A resource. The form and table are built per request from the [`Scope`] (operation,
/// record, user), so they can depend on them with ordinary code.
pub trait Resource: Send + Sync + 'static {
    /// The URL segment: `posts`.
    fn slug(&self) -> &str;

    /// `post` and `posts`.
    fn model_label(&self) -> &str;
    fn plural_model_label(&self) -> &str;

    /// A Lucide icon name for the navigation.
    fn navigation_icon(&self) -> &str {
        "file-text"
    }

    fn navigation_group(&self) -> Option<&str> {
        None
    }

    fn navigation_sort(&self) -> i32 {
        0
    }

    /// The navigation label (default: the plural label, capitalised).
    fn navigation_label(&self) -> String {
        crate::support::headline(self.plural_model_label())
    }

    /// The attribute that names a record in headings and breadcrumbs.
    fn record_title_attribute(&self) -> Option<&str> {
        None
    }

    /// The columns global search looks in (default: the record title attribute); empty
    /// keeps the resource out of global search. Only these declared names reach SQL.
    fn globally_searchable_attributes(&self) -> Vec<String> {
        self.record_title_attribute().map(str::to_owned).into_iter().collect()
    }

    /// At most this many global search results per resource (50).
    fn global_search_results_limit(&self) -> u64 {
        50
    }

    /// Where the records come from.
    fn source(&self) -> Arc<dyn DataSource>;

    fn form(&self, scope: &Scope) -> Form;

    fn table(&self, scope: &Scope) -> Table;

    /// Nested under another resource's records (`/posts/{post}/comments`): the parent resource's
    /// slug and the relationship (declared on the parent's source) that holds this resource's
    /// records. A nested resource has no top-level pages and no navigation item. Its records
    /// are read through its own `source()` (its relationships and casts) when the relationship
    /// is has-many, kept to the parent record, which sets the foreign key on create.
    fn parent(&self) -> Option<ParentResource> {
        None
    }

    /// Relation managers under a record's edit page.
    fn relations(&self) -> Vec<crate::relations::RelationManager> {
        Vec::new()
    }

    /// Widgets above the list's table.
    fn header_widgets(&self) -> Vec<Arc<dyn crate::widgets::Widget>> {
        Vec::new()
    }

    /// Widgets below the list's table.
    fn footer_widgets(&self) -> Vec<Arc<dyn crate::widgets::Widget>> {
        Vec::new()
    }

    /// The record's infolist, shown on its view page (`/{slug}/{record}`). A resource without
    /// one has no view page.
    fn infolist(&self, scope: &Scope) -> Option<Infolist> {
        let _ = scope;
        None
    }

    /// The header actions of a page (`list`, `create`, `edit`): a "New …" button on the list by
    /// default. Return [`ActionItem`](crate::actions::ActionItem)s built for the scope.
    fn header_actions(&self, page: &str, scope: &Scope) -> Vec<crate::actions::ActionItem> {
        let _ = scope;

        if page == "list" { vec![crate::actions::CreateAction::make().into()] } else { Vec::new() }
    }

    /// Whether the form of a page (`create` or `edit`) is a wizard, as PHP's `HasWizard` Create
    /// pages: the form block says `wizard: true` and the renderers show its buttons (Create,
    /// Create & create another, Cancel; Save on edit) on the wizard's last step only, so the
    /// record can't be saved before every step was seen. Return `form()` with a
    /// [`Wizard`](crate::layout::Wizard) of steps for those pages. A `Wizard` in a form of a
    /// page that says `false` (the default) keeps the buttons on every step.
    fn has_wizard(&self, page: &str) -> bool {
        let _ = page;
        false
    }

    /// Authorisation, per ability: `view_any`, `create`, `update`, `delete`. Allowed by default;
    /// check the scope's user (and record) to refuse.
    fn can(&self, ability: Ability, scope: &Scope) -> BoxFuture<'_, bool> {
        let _ = (ability, scope);
        Box::pin(async { true })
    }
}

/// Where a nested resource sits: `ParentResource::new("posts", "comments")`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParentResource {
    /// The parent resource's slug.
    pub resource: String,
    /// The has-many relationship of the parent's source that holds this resource's records.
    pub relationship: String,
}

impl ParentResource {
    /// `ParentResource::new("posts", "comments")`.
    pub fn new(resource: impl Into<String>, relationship: impl Into<String>) -> Self {
        Self { resource: resource.into(), relationship: relationship.into() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ability {
    ViewAny,
    View,
    Create,
    Update,
    Delete,
    Restore,
    ForceDelete,
    Replicate,
}
