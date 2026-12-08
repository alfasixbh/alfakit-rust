//! # AlfaKit for Laravel Rust
//!
//! Admin panels for [Laravel Rust](https://laravel.com/rust), rendered by AlfaKit's React, Vue
//! and Svelte frontends (`@alfakit/react`, `@alfakit/vue`, `@alfakit/svelte`). The server side of
//! AlfaKit: panels, resources, forms, tables and actions described in Rust and sent to the
//! frontend in AlfaKit's schema contract, the same JSON the PHP package sends.
//!
//! ```ignore
//! use alfakit::prelude::*;
//!
//! pub fn routes(route: &mut Router) {
//!     Panel::<User>::new("admin").brand("Acme").resource(PostResource).routes(route);
//! }
//! ```

pub mod actions;
pub mod auth;
pub mod component;
pub mod forms;
mod http;
pub mod i18n;
pub mod layout;
pub mod localization;
pub mod navigation;
pub mod pages;
pub mod panel;
pub mod record;
pub mod resource;
pub mod scope;
pub mod source;
pub mod support;
pub mod tables;
pub mod theme;
pub mod token;
pub mod validation;

pub use component::{Component, Field};
pub use auth::{ProfileUpdate, Registration};
pub use localization::Locale;
pub use navigation::{MenuItem, NavigationGroup, NavigationItem};
pub use pages::{Dashboard, Page};
pub use panel::{HasPanelUser, Panel, ToastPosition, Visit};
pub use record::Record;
pub use resource::{Ability, Resource};
pub use scope::{Operation, PanelUser, Scope};
pub use source::{DataSource, TableSource};

/// Everything a panel definition usually needs.
pub mod prelude {
    pub use crate::actions::{Action, ActionCall, ActionOutcome, Modal, create_action, delete_action, edit_action};
    pub use crate::forms::{Form, Select, TextInput, Textarea, Toggle};
    pub use crate::layout::{Grid, Section};
    pub use crate::tables::{Table, TextColumn};
    pub use crate::{
        Ability, Component, Dashboard, DataSource, HasPanelUser, Locale, MenuItem, NavigationGroup, NavigationItem, Operation, Page, Panel, PanelUser, ProfileUpdate, Record,
        Registration, Resource, Scope, TableSource, ToastPosition, columns, schema,
    };
    pub use crate::localization::SwitcherPosition;
    pub use crate::source::BoxFuture;
    pub use crate::theme::FontProvider;
}
