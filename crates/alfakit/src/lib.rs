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
pub mod component;
pub mod console;
pub mod forms;
mod http;
pub mod layout;
pub mod panel;
pub mod record;
pub mod relations;
pub mod resource;
pub mod scope;
pub mod source;
pub mod support;
pub mod tables;
pub mod token;
pub mod validation;
pub mod widgets;

pub use component::{Component, Field};
pub use console::AlfakitServiceProvider;
pub use panel::{HasPanelUser, Panel};
pub use record::Record;
pub use resource::{Ability, ParentResource, Resource};
pub use scope::{Operation, PanelUser, Scope};
pub use source::{Cast, Constraint, DataSource, TableSource};

/// Everything a panel definition usually needs.
pub mod prelude {
    pub use crate::actions::{Action, ActionCall, ActionOutcome, Modal, create_action, delete_action, edit_action};
    pub use crate::forms::{Form, Select, TextInput, Textarea, Toggle};
    pub use crate::layout::{Grid, Section};
    pub use crate::relations::RelationManager;
    pub use crate::tables::{
        Average, BulkAction, BulkActionGroup, CheckboxColumn, ColorColumn, Count, Filter, Group, IconColumn, ImageColumn, Indicator, Range, SelectColumn, SelectFilter, Sum, Table, TernaryFilter, TextColumn,
        TextInputColumn, ToggleColumn, TrashedFilter, delete_bulk_action, force_delete_bulk_action, restore_bulk_action,
    };
    pub use crate::widgets::{ChartWidget, CustomWidget, Dashboard, Stat, StatsOverviewWidget, TableWidget, Widget, WidgetContext};
    pub use crate::filters;
    pub use crate::{Ability, Cast, Component, Constraint, DataSource, HasPanelUser, Operation, Panel, PanelUser, ParentResource, Record, Resource, Scope, TableSource, columns, schema};
}
