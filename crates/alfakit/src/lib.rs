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
pub mod forms;
mod http;
pub mod layout;
pub mod notifications;
pub mod panel;
pub mod record;
pub mod resource;
pub mod scope;
pub mod source;
pub mod support;
pub mod tables;
pub mod token;
pub mod validation;

pub use component::{Component, Field};
pub use panel::{HasPanelUser, Panel};
pub use record::Record;
pub use resource::{Ability, Resource};
pub use scope::{Operation, PanelUser, Scope};
pub use source::{DataSource, TableSource};

/// Everything a panel definition usually needs.
pub mod prelude {
    pub use crate::actions::{
        Action, ActionCall, ActionContext, ActionGroup, ActionItem, ActionOutcome, ActionOwner, AssociateAction, AttachAction, BulkAction, BulkActionGroup,
        CreateAction, DeleteAction, DeleteBulkAction, DetachAction, DetachBulkAction, DissociateAction, DissociateBulkAction, EditAction, ForceDeleteAction,
        ForceDeleteBulkAction, Interrupt, Modal, ReplicateAction, RestoreAction, RestoreBulkAction, ViewAction, create_action, delete_action, edit_action,
    };
    pub use crate::notifications::{Notification, NotificationAction};
    pub use crate::forms::{Form, Select, TextInput, Textarea, Toggle};
    pub use crate::layout::{Grid, Section};
    pub use crate::tables::{Table, TextColumn};
    pub use crate::{Ability, Component, DataSource, HasPanelUser, Operation, Panel, PanelUser, Record, Resource, Scope, TableSource, columns, schema};
}
