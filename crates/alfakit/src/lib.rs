//! # AlfaKit for Laravel Rust
//!
//! Admin panels for [Laravel Rust](https://laravel.com/rust): the server side of
//! [AlfaKit](https://alfakit.dev), ported from its PHP package. Panels, resources, forms,
//! tables, actions, infolists and widgets are described in Rust and sent to the browser as
//! AlfaKit's schema contract, the same JSON the PHP package sends, so the unchanged
//! `@alfakit/react` renderer draws them with Inertia. Validation, authorisation and queries
//! stay on the server.
//!
//! **Status: beta.** The crate targets Laravel Rust 0.3. See the
//! [feature parity page](https://alfakit.dev/docs/rust/parity) for what is ported.
//!
//! ## Getting started
//!
//! Add the crate, register [`AlfakitServiceProvider`] and run `laravel alfakit:install`: it
//! writes the panel module, its frontend entry and root view, and routes the panel. Then
//! `laravel make:alfakit-resource Post --generate` writes a resource from the `posts` table.
//! The [installation guide](https://alfakit.dev/docs/rust/installation) has every step.
//!
//! ## A resource
//!
//! A [`Resource`] names its records, where they are stored (a [`DataSource`], usually a
//! [`TableSource`] over one table), and builds its form and table for each request's
//! [`Scope`]:
//!
//! ```
//! use std::sync::Arc;
//!
//! use alfakit::prelude::*;
//!
//! pub struct PostResource;
//!
//! impl Resource for PostResource {
//!     fn slug(&self) -> &str {
//!         "posts"
//!     }
//!
//!     fn model_label(&self) -> &str {
//!         "Post"
//!     }
//!
//!     fn plural_model_label(&self) -> &str {
//!         "Posts"
//!     }
//!
//!     fn source(&self) -> Arc<dyn DataSource> {
//!         Arc::new(TableSource::new("posts"))
//!     }
//!
//!     fn form(&self, _scope: &Scope) -> Form {
//!         Form::new().schema(schema![
//!             TextInput::make("title").required().max_length(255),
//!             Select::make("status").options([("draft", "Draft"), ("published", "Published")]).required(),
//!             Textarea::make("body"),
//!         ])
//!     }
//!
//!     fn table(&self, _scope: &Scope) -> Table {
//!         Table::new()
//!             .columns(columns![
//!                 TextColumn::make("title").searchable().sortable(),
//!                 TextColumn::make("status").badge(),
//!             ])
//!             .paginated([10, 25, 50])
//!     }
//! }
//! ```
//!
//! ## A panel
//!
//! A [`Panel`] serves its resources, pages and dashboard under one path, for one user type
//! (any model that implements [`HasPanelUser`]), with its own sign-in page:
//!
//! ```
//! # use std::sync::Arc;
//! # use alfakit::prelude::*;
//! # struct PostResource;
//! # impl Resource for PostResource {
//! #     fn slug(&self) -> &str { "posts" }
//! #     fn model_label(&self) -> &str { "Post" }
//! #     fn plural_model_label(&self) -> &str { "Posts" }
//! #     fn source(&self) -> Arc<dyn DataSource> { Arc::new(TableSource::new("posts")) }
//! #     fn form(&self, _scope: &Scope) -> Form { Form::new() }
//! #     fn table(&self, _scope: &Scope) -> Table { Table::new() }
//! # }
//! use laravel::routing::Router;
//!
//! pub fn routes<User: HasPanelUser>(route: &mut Router) {
//!     Panel::<User>::new("admin")
//!         .path("admin")
//!         .brand("Acme")
//!         .root_view("alfakit")
//!         .login()
//!         .resource(PostResource)
//!         .routes(route);
//! }
//! ```
//!
//! Most of what a panel definition needs is in [`prelude`].

pub mod actions;
pub mod auth;
pub mod component;
pub mod console;
pub mod format;
pub mod forms;
pub mod html;
mod http;
pub mod i18n;
pub mod icons;
pub mod infolists;
pub mod layout;
pub mod localization;
pub mod navigation;
pub mod notifications;
pub mod pages;
pub mod panel;
pub mod record;
pub mod relations;
pub mod resource;
pub mod scope;
pub mod source;
pub mod support;
pub mod tables;
pub mod theme;
mod throttle;
pub mod token;
pub mod validation;
pub mod widgets;

pub use auth::{ProfileUpdate, Registration};
pub use component::{Component, Field};
pub use console::AlfakitServiceProvider;
pub use localization::Locale;
pub use navigation::{MenuItem, NavigationGroup, NavigationItem};
pub use pages::{Dashboard, Page};
pub use panel::{HasPanelUser, Panel, ToastPosition, Visit};
pub use record::Record;
pub use resource::{Ability, ParentResource, Resource};
pub use scope::{Operation, PanelUser, Scope};
pub use source::{Cast, Constraint, DataSource, TableSource};

/// Everything a panel definition usually needs.
pub mod prelude {
    pub use crate::actions::{
        Action, ActionCall, ActionContext, ActionGroup, ActionItem, ActionOutcome, ActionOwner, AssociateAction, AttachAction, BulkAction, BulkActionGroup, CreateAction, DeleteAction,
        DeleteBulkAction, DetachAction, DetachBulkAction, DissociateAction, DissociateBulkAction, EditAction, ForceDeleteAction, ForceDeleteBulkAction, Interrupt, Modal, ReplicateAction,
        RestoreAction, RestoreBulkAction, ViewAction, create_action, delete_action, edit_action,
    };
    pub use crate::forms::{Checkbox, CheckboxList, Form, Hidden, Radio, Select, StateUpdate, TextInput, Textarea, Toggle, ToggleButtons};
    pub use crate::html::HtmlString;
    pub use crate::infolists::{CodeEntry, ColorEntry, EnumCase, IconEntry, ImageEntry, Infolist, KeyValueEntry, RepeatableEntry, TextEntry, ViewEntry};
    pub use crate::layout::{
        Actions as SchemaActions, Callout, EmptyState, Fieldset, Flex, Grid, Group, Html, Icon, Image, Placeholder, Section, Split, Step, Tab, Tabs, Text, UnorderedList, View, Wizard,
    };
    pub use crate::notifications::{Notification, NotificationAction};
    pub use crate::relations::RelationManager;
    // The tables' row grouping is `alfakit::tables::Group` (the prelude's `Group` is the schema component).
    pub use crate::filters;
    pub use crate::localization::SwitcherPosition;
    pub use crate::source::{BoxFuture, Operator};
    pub use crate::tables::{
        Average, CheckboxColumn, ColorColumn, Count, Filter, IconColumn, ImageColumn, Indicator, Range, SelectColumn, SelectFilter, Sum, Table, TernaryFilter, TextColumn, TextInputColumn,
        ToggleColumn, TrashedFilter,
    };
    pub use crate::theme::FontProvider;
    pub use crate::widgets::{ChartWidget, CustomWidget, Stat, StatsOverviewWidget, TableWidget, Widget, WidgetContext};
    pub use crate::{
        Ability, Cast, Component, Constraint, Dashboard, DataSource, HasPanelUser, Locale, MenuItem, NavigationGroup, NavigationItem, Operation, Page, Panel, PanelUser, ParentResource, ProfileUpdate,
        Record, Registration, Resource, Scope, TableSource, ToastPosition, columns, schema,
    };
}
