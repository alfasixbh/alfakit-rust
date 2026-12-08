//! Resources: a table of records managed from the panel, with a list page (its table) and
//! create and edit pages (its form).

use std::sync::Arc;

use crate::forms::Form;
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

    /// Authorisation, per ability: `view_any`, `create`, `update`, `delete`. Allowed by default;
    /// check the scope's user (and record) to refuse.
    fn can(&self, ability: Ability, scope: &Scope) -> BoxFuture<'_, bool> {
        let _ = (ability, scope);
        Box::pin(async { true })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ability {
    ViewAny,
    View,
    Create,
    Update,
    Delete,
}
