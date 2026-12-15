//! Actions: buttons on pages, table rows, toolbars and modals. An action opens a URL, or
//! opens a modal (a confirmation, content, a form) and runs a handler on the server.
//!
//! ```
//! use alfakit::prelude::*;
//!
//! let publish = Action::make("publish")
//!     .icon("send")
//!     .form(schema![TextInput::make("note").required()])
//!     .action(|call| Box::pin(async move {
//!         call.notify(Notification::make().title(format!("Published: {}", call.data["note"])).success());
//!         Ok(ActionOutcome::default())
//!     }));
//! ```
//!
//! The JSON is the PHP package's (`Action::toSchema()`, `toModalSchema()`); the action
//! endpoints in `http/actions.rs` run them as PHP's `ActionController` does.

mod action;
mod context;
mod group;
pub mod lang;
mod modal;
mod prebuilt;
mod prop;
mod run;

pub(crate) use run::{constraint_failure, is_constraint_violation};
pub mod text;

pub use action::{Action, ActionResult, Handler, Modal, ModalContent, PASSWORD_CONFIRMATION_INPUT, PATH_SEPARATOR};
pub use context::{ActionContext, ActionOwner, OwnerCan, OwnerForm, OwnerUrl, Relationship, RelationshipKind};
pub use group::{ActionGroup, ActionItem, BulkActionGroup, find, schemas};
pub use modal::{ModalResponse, modal_schema};
pub use prebuilt::{
    AssociateAction, AttachAction, CreateAction, DeleteAction, DeleteBulkAction, DetachAction, DetachBulkAction, DissociateAction, DissociateBulkAction, EditAction, ForceDeleteAction,
    ForceDeleteBulkAction, ReplicateAction, RestoreAction, RestoreBulkAction, ViewAction, create_action, delete_action, edit_action,
};
pub use prop::Prop;
pub use run::{
    ActionCall, ActionOutcome, Download, Hook, Interrupt, PASSWORD_CONFIRMED_AT, RunEnv, RunOutcome, RunRequest, RunStatus, abilities_allow, ancestors_allow, execute,
    is_password_confirmation_required,
};

/// A bulk action: `BulkAction::make("archive")` is `Action::make("archive").bulk()`.
pub struct BulkAction;

impl BulkAction {
    #[allow(clippy::new_ret_no_self)]
    /// A bulk action named `name`.
    pub fn make(name: impl Into<String>) -> Action {
        Action::make(name).bulk()
    }
}
