//! AlfaKit for Laravel Rust: a proof of concept.
//!
//! The server half of AlfaKit, rewritten in Rust for one panel with database-backed resources.
//! It sends the same schema contract that the PHP package sends, so the published
//! `@alfakit/react` renders it unchanged. Only what a list, create and edit page with a table
//! and a form need is here; see `README-ALFAKIT.md` at the root of this app.

mod handlers;
mod panel;
mod schema;
mod token;

pub use handlers::routes;
pub use panel::{Panel, register};
pub use schema::{Column, Field, Kind};

/// A table in the database, managed from the panel: what its list page shows and what its
/// form edits.
pub trait Resource: Send + Sync + 'static {
    /// The URL segment, e.g. `posts`.
    fn slug(&self) -> &'static str;

    /// The database table.
    fn table(&self) -> &'static str;

    /// Singular and plural labels, e.g. `post` and `posts`.
    fn model_label(&self) -> &'static str;
    fn plural_model_label(&self) -> &'static str;

    /// A Lucide icon name for the navigation.
    fn icon(&self) -> &'static str {
        "file-text"
    }

    fn columns(&self) -> Vec<Column>;

    fn fields(&self) -> Vec<Field>;

    /// The column whose value names a record in headings and breadcrumbs.
    fn title_column(&self) -> &'static str;

    /// Records per page.
    fn per_page(&self) -> u64 {
        10
    }

    /// The column and direction a list is sorted by when the user chose none.
    fn default_sort(&self) -> (&'static str, &'static str) {
        ("id", "desc")
    }
}

/// `post` → `Post`, for headings.
pub(crate) fn headline(text: &str) -> String {
    let mut characters = text.chars();

    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => String::new(),
    }
}
