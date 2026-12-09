//! The translation keys of the text actions send (the PHP package's `lang/en/actions.php`,
//! embedded from `lang/*.json`); each is translated for the request's locale with the scope.

use crate::scope::Scope;

/// The confirmation modal's description.
pub const CONFIRMATION: &str = "actions.modal.confirmation";
/// The confirmation modal's submit button.
pub const CONFIRM: &str = "actions.modal.confirm";
/// A modal's submit button.
pub const SUBMIT: &str = "actions.modal.submit";
/// A modal's cancel button.
pub const CANCEL: &str = "actions.modal.cancel";
/// A read-only modal's close button.
pub const CLOSE: &str = "actions.modal.close";
/// "Create & create another".
pub const CREATE_ANOTHER: &str = "actions.create.create_another";
/// The label of a bulk action group.
pub const BULK_ACTIONS: &str = "tables.selection.bulk_actions";
/// The title of the rate-limited notification.
pub const RATE_LIMITED: &str = "actions.rate_limited.title";
/// A wrong password.
pub const PASSWORD_INCORRECT: &str = "actions.password_confirmation.incorrect";

/// The body of the rate-limited notification.
pub fn rate_limited_body(scope: &Scope, seconds: u64) -> String {
    scope.choice("actions.rate_limited.body", seconds as i64, &[("seconds", &seconds.to_string())])
}

/// Too many wrong passwords.
pub fn password_throttled(scope: &Scope, seconds: u64) -> String {
    scope.t_with("actions.password_confirmation.throttled", &[("seconds", &seconds.to_string())])
}

/// Selected records the user may not change were skipped.
pub fn unauthorized_records(scope: &Scope, count: usize) -> String {
    scope.choice("actions.bulk.unauthorized_records", count as i64, &[])
}

/// Some (or all) of a bulk action's records failed.
pub fn bulk_failed(scope: &Scope, failed: usize, total: usize) -> String {
    if failed == total {
        scope.choice("actions.bulk.all_failed", total as i64, &[])
    } else {
        scope.choice("actions.bulk.some_failed", failed as i64, &[("failure", &failed.to_string()), ("total", &total.to_string())])
    }
}

/// Prebuilt actions' labels, modal headings, buttons and notifications (`:label` is the model
/// label or the record's title).
pub mod prebuilt {
    use crate::actions::ActionContext;

    pub const CREATE_LABEL: &str = "actions.create.label";
    pub const CREATE_HEADING: &str = "actions.create.modal.heading";
    pub const CREATE_SUBMIT: &str = "actions.create.modal.submit";
    pub const CREATED: &str = "actions.create.notification";
    pub const EDIT_LABEL: &str = "actions.edit.label";
    pub const EDIT_HEADING: &str = "actions.edit.modal.heading";
    pub const EDIT_SUBMIT: &str = "actions.edit.modal.submit";
    pub const SAVED: &str = "actions.edit.notification";
    pub const VIEW_LABEL: &str = "actions.view.label";
    pub const VIEW_HEADING: &str = "actions.view.modal.heading";
    pub const DELETE_LABEL: &str = "actions.delete.label";
    pub const DELETE_HEADING: &str = "actions.delete.modal.heading";
    pub const DELETE_BULK_HEADING: &str = "actions.delete.bulk.heading";
    pub const DELETE_SUBMIT: &str = "actions.delete.modal.submit";
    pub const DELETED: &str = "actions.delete.notification";
    pub const FORCE_DELETE_LABEL: &str = "actions.force_delete.label";
    pub const FORCE_DELETE_HEADING: &str = "actions.force_delete.modal.heading";
    pub const FORCE_DELETE_BULK_HEADING: &str = "actions.force_delete.bulk.heading";
    pub const FORCE_DELETE_DESCRIPTION: &str = "actions.force_delete.modal.description";
    pub const FORCE_DELETE_SUBMIT: &str = "actions.force_delete.modal.submit";
    pub const FORCE_DELETED: &str = "actions.force_delete.notification";
    pub const RESTORE_LABEL: &str = "actions.restore.label";
    pub const RESTORE_HEADING: &str = "actions.restore.modal.heading";
    pub const RESTORE_BULK_HEADING: &str = "actions.restore.bulk.heading";
    pub const RESTORE_SUBMIT: &str = "actions.restore.modal.submit";
    pub const RESTORED: &str = "actions.restore.notification";
    pub const REPLICATE_LABEL: &str = "actions.replicate.label";
    pub const REPLICATE_HEADING: &str = "actions.replicate.modal.heading";
    pub const REPLICATE_SUBMIT: &str = "actions.replicate.modal.submit";
    pub const REPLICATED: &str = "actions.replicate.notification";
    pub const ASSOCIATE_LABEL: &str = "actions.associate.label";
    pub const ASSOCIATE_HEADING: &str = "actions.associate.modal.heading";
    pub const ASSOCIATE_SUBMIT: &str = "actions.associate.modal.submit";
    pub const ASSOCIATED: &str = "actions.associate.notification";
    pub const DISSOCIATE_LABEL: &str = "actions.dissociate.label";
    pub const DISSOCIATE_HEADING: &str = "actions.dissociate.modal.heading";
    pub const DISSOCIATE_SUBMIT: &str = "actions.dissociate.modal.submit";
    pub const DISSOCIATE_BULK_HEADING: &str = "actions.dissociate_bulk.heading";
    pub const DISSOCIATED: &str = "actions.dissociate.notification";
    pub const ATTACH_LABEL: &str = "actions.attach.label";
    pub const ATTACH_HEADING: &str = "actions.attach.modal.heading";
    pub const ATTACH_SUBMIT: &str = "actions.attach.modal.submit";
    pub const ATTACHED: &str = "actions.attach.notification";
    pub const DETACH_LABEL: &str = "actions.detach.label";
    pub const DETACH_HEADING: &str = "actions.detach.modal.heading";
    pub const DETACH_SUBMIT: &str = "actions.detach.modal.submit";
    pub const DETACH_BULK_HEADING: &str = "actions.detach_bulk.heading";
    pub const DETACHED: &str = "actions.detach.notification";

    /// A line with `:label` filled in, for the context's locale.
    pub fn with_label(context: &ActionContext, key: &str, label: &str) -> String {
        context.scope.t_with(key, &[("label", label)])
    }

    /// A label translated per request: `.label(t(EDIT_LABEL))`.
    pub fn t(key: &'static str) -> impl Fn(&ActionContext) -> String + Send + Sync + 'static {
        move |context: &ActionContext| context.scope.t(key)
    }

    /// [`t`] for settings that may be empty (modal headings and descriptions).
    pub fn t_some(key: &'static str) -> impl Fn(&ActionContext) -> Option<String> + Send + Sync + 'static {
        move |context: &ActionContext| Some(context.scope.t(key))
    }
}
