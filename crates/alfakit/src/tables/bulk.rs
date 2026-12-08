//! Bulk actions: buttons over the selected records of a table (or every record matching its
//! filters and search, "select all"). The renderer posts them to the action endpoint with
//! `records` (the selected keys) or `allRecords`, and `bulk=1`.
//!
//! The schema of a bulk action is an [`Action`]'s; its handler receives the records.

use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::actions::{Action, ActionOutcome, Modal};
use crate::record::Record;
use crate::scope::Scope;
use crate::source::{BoxFuture, DataSource};

/// The UI strings of bulk actions.
pub mod strings {
    pub const GROUP_LABEL: &str = "Bulk actions";
    pub const DELETE: &str = "Delete";
    pub const DELETE_HEADING: &str = "Delete selected records";
    pub const DELETED: &str = "Deleted";
    pub const RESTORE: &str = "Restore";
    pub const RESTORE_HEADING: &str = "Restore selected records";
    pub const RESTORED: &str = "Restored";
    pub const FORCE_DELETE: &str = "Force delete";
    pub const FORCE_DELETE_HEADING: &str = "Force delete selected records";
}

/// What a bulk action's handler receives.
pub struct BulkCall {
    pub scope: Scope,
    /// The selected records (selectable ones only).
    pub records: Vec<Record>,
    /// The modal form's data.
    pub data: Map<String, Value>,
    pub source: Arc<dyn DataSource>,
}

pub type BulkHandler = Arc<dyn Fn(BulkCall) -> BoxFuture<'static, laravel::Result<ActionOutcome>> + Send + Sync>;

/// An action over selected records.
#[derive(Clone)]
pub struct BulkAction {
    pub(crate) action: Action,
    pub(crate) handler: Option<BulkHandler>,
    pub(crate) deselect_records_after_completion: bool,
    pub(crate) hidden: bool,
}

impl BulkAction {
    pub fn make(name: impl Into<String>) -> Self {
        Self { action: Action::make(name), handler: None, deselect_records_after_completion: true, hidden: false }
    }

    pub fn name(&self) -> &str {
        self.action.name()
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.action = self.action.label(label);
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.action = self.action.icon(icon);
        self
    }

    #[must_use]
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.action = self.action.color(color);
        self
    }

    /// Asks before running.
    #[must_use]
    pub fn requires_confirmation(mut self) -> Self {
        self.action = self.action.requires_confirmation();
        self
    }

    #[must_use]
    pub fn modal(mut self, modal: Modal) -> Self {
        self.action = self.action.modal(modal);
        self
    }

    /// Runs on the server with the selected records: `action(|call| Box::pin(async move { … }))`.
    #[must_use]
    pub fn action(mut self, handler: impl Fn(BulkCall) -> BoxFuture<'static, laravel::Result<ActionOutcome>> + Send + Sync + 'static) -> Self {
        // The schema says `hasAction`; the records handler is what runs.
        self.action = self.action.action(|_| Box::pin(async { Ok(ActionOutcome::default()) }));
        self.handler = Some(Arc::new(handler));
        self
    }

    /// Keeps the selection after the action (`deselectRecordsAfterCompletion(false)`).
    #[must_use]
    pub fn keep_selection(mut self) -> Self {
        self.deselect_records_after_completion = false;
        self
    }

    #[must_use]
    pub fn hidden(mut self) -> Self {
        self.hidden = true;
        self
    }

    pub fn handler(&self) -> Option<&BulkHandler> {
        self.handler.as_ref()
    }

    pub fn is_visible(&self) -> bool {
        !self.hidden
    }

    pub fn has_modal(&self) -> bool {
        self.action.modal_options().is_some()
    }

    pub fn deselects_records(&self) -> bool {
        self.deselect_records_after_completion
    }

    /// The action in the schema contract.
    pub fn schema(&self, scope: &Scope) -> Value {
        self.action.schema_for(None, scope)
    }

    /// The modal JSON (`ActionModalSchema`); its heading names the selection.
    pub fn modal_schema(&self) -> Value {
        self.action.modal_schema(None, None)
    }
}

/// An entry of a table's bulk actions: an action, or a group of them under one menu.
#[derive(Clone)]
pub enum BulkEntry {
    Action(BulkAction),
    Group { label: Option<String>, icon: Option<String>, actions: Vec<BulkAction> },
}

impl From<BulkAction> for BulkEntry {
    fn from(action: BulkAction) -> Self {
        Self::Action(action)
    }
}

impl BulkEntry {
    /// The actions of the entry.
    pub fn actions(&self) -> Vec<&BulkAction> {
        match self {
            Self::Action(action) => vec![action],
            Self::Group { actions, .. } => actions.iter().collect(),
        }
    }

    /// The entry in the schema contract, or `None` when nothing in it is visible.
    pub fn schema(&self, scope: &Scope) -> Option<Value> {
        match self {
            Self::Action(action) => action.is_visible().then(|| action.schema(scope)),
            Self::Group { label, icon, actions } => {
                let actions: Vec<Value> = actions.iter().filter(|action| action.is_visible()).map(|action| action.schema(scope)).collect();

                (!actions.is_empty()).then(|| {
                    json!({
                        "type": "ActionGroup",
                        "label": label.clone().unwrap_or_else(|| strings::GROUP_LABEL.to_owned()),
                        "icon": icon.clone().unwrap_or_else(|| "ellipsis-vertical".to_owned()),
                        "variant": "outline",
                        "actions": actions,
                    })
                })
            }
        }
    }
}

/// `BulkActionGroup::make([…])`: bulk actions under one "Bulk actions" menu.
pub struct BulkActionGroup;

impl BulkActionGroup {
    #[allow(clippy::new_ret_no_self)]
    pub fn make(actions: Vec<BulkAction>) -> BulkEntry {
        BulkEntry::Group { label: None, icon: None, actions }
    }
}

/// Deletes the selected records after a confirmation.
pub fn delete_bulk_action() -> BulkAction {
    BulkAction::make("delete")
        .label(strings::DELETE)
        .icon("trash-2")
        .color("danger")
        .modal(Modal { heading: Some(strings::DELETE_HEADING.into()), ..Modal::default() })
        .action(|call| {
            Box::pin(async move {
                for record in call.records {
                    call.source.delete(record.key).await?;
                }

                Ok(ActionOutcome::notify(strings::DELETED))
            })
        })
}

/// Restores the selected trashed records.
pub fn restore_bulk_action() -> BulkAction {
    BulkAction::make("restore")
        .label(strings::RESTORE)
        .icon("rotate-ccw")
        .color("gray")
        .modal(Modal { heading: Some(strings::RESTORE_HEADING.into()), ..Modal::default() })
        .action(|call| {
            Box::pin(async move {
                for record in call.records {
                    call.source.restore(record.key).await?;
                }

                Ok(ActionOutcome::notify(strings::RESTORED))
            })
        })
}

/// Deletes the selected records for good.
pub fn force_delete_bulk_action() -> BulkAction {
    BulkAction::make("forceDelete")
        .label(strings::FORCE_DELETE)
        .icon("trash-2")
        .color("danger")
        .modal(Modal { heading: Some(strings::FORCE_DELETE_HEADING.into()), ..Modal::default() })
        .action(|call| {
            Box::pin(async move {
                for record in call.records {
                    call.source.force_delete(record.key).await?;
                }

                Ok(ActionOutcome::notify(strings::DELETED))
            })
        })
}
