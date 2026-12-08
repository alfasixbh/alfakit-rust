//! The English text actions send (the PHP package's `lang/en/actions.php`), in one place so it
//! can be translated later.

/// The confirmation modal's description.
pub const CONFIRMATION: &str = "Are you sure you would like to do this?";
/// The confirmation modal's submit button.
pub const CONFIRM: &str = "Confirm";
/// A modal's submit button.
pub const SUBMIT: &str = "Submit";
/// A modal's cancel button.
pub const CANCEL: &str = "Cancel";
/// A read-only modal's close button.
pub const CLOSE: &str = "Close";
/// "Create & create another".
pub const CREATE_ANOTHER: &str = "Create & create another";
/// The label of a bulk action group.
pub const BULK_ACTIONS: &str = "Bulk actions";
/// The title of the rate-limited notification.
pub const RATE_LIMITED: &str = "Too many attempts";
/// A wrong password.
pub const PASSWORD_INCORRECT: &str = "The password is incorrect.";

/// The body of the rate-limited notification.
pub fn rate_limited_body(seconds: u64) -> String {
    if seconds == 1 { "Please wait 1 second before trying again.".into() } else { format!("Please wait {seconds} seconds before trying again.") }
}

/// Too many wrong passwords.
pub fn password_throttled(seconds: u64) -> String {
    format!("Too many attempts. Try again in {seconds} seconds.")
}

/// Selected records the user may not change were skipped.
pub fn unauthorized_records(count: usize) -> String {
    if count == 1 {
        "1 selected record was skipped because you are not allowed to change it.".into()
    } else {
        format!("{count} selected records were skipped because you are not allowed to change them.")
    }
}

/// Some (or all) of a bulk action's records failed.
pub fn bulk_failed(failed: usize, total: usize) -> String {
    match (failed == total, total) {
        (true, 1) => "The record could not be processed.".into(),
        (true, _) => format!("None of the {total} records could be processed."),
        _ => format!("{failed} of {total} records could not be processed."),
    }
}

/// Prebuilt actions' labels, modal headings, buttons and notifications (`:label` is the model
/// label or the record's title).
pub mod prebuilt {
    /// "New :label".
    pub const CREATE_LABEL: &str = "New :label";
    /// "Create :label".
    pub const CREATE_HEADING: &str = "Create :label";
    /// "Create".
    pub const CREATE_SUBMIT: &str = "Create";
    /// "Created".
    pub const CREATED: &str = "Created";
    /// "Edit".
    pub const EDIT_LABEL: &str = "Edit";
    /// "Edit :label".
    pub const EDIT_HEADING: &str = "Edit :label";
    /// "Save".
    pub const EDIT_SUBMIT: &str = "Save";
    /// "Saved".
    pub const SAVED: &str = "Saved";
    /// "View".
    pub const VIEW_LABEL: &str = "View";
    /// "View :label".
    pub const VIEW_HEADING: &str = "View :label";
    /// "Delete".
    pub const DELETE_LABEL: &str = "Delete";
    /// "Delete :label".
    pub const DELETE_HEADING: &str = "Delete :label";
    /// "Delete selected records".
    pub const DELETE_BULK_HEADING: &str = "Delete selected records";
    /// "Delete".
    pub const DELETE_SUBMIT: &str = "Delete";
    /// "Deleted".
    pub const DELETED: &str = "Deleted";
    /// "Force delete".
    pub const FORCE_DELETE_LABEL: &str = "Force delete";
    /// "Permanently delete :label".
    pub const FORCE_DELETE_HEADING: &str = "Permanently delete :label";
    /// "Permanently delete selected records".
    pub const FORCE_DELETE_BULK_HEADING: &str = "Permanently delete selected records";
    /// "This cannot be undone.".
    pub const FORCE_DELETE_DESCRIPTION: &str = "This cannot be undone.";
    /// "Deleted permanently".
    pub const FORCE_DELETED: &str = "Deleted permanently";
    /// "Restore".
    pub const RESTORE_LABEL: &str = "Restore";
    /// "Restore :label".
    pub const RESTORE_HEADING: &str = "Restore :label";
    /// "Restore selected records".
    pub const RESTORE_BULK_HEADING: &str = "Restore selected records";
    /// "Restored".
    pub const RESTORED: &str = "Restored";
    /// "Replicate".
    pub const REPLICATE_LABEL: &str = "Replicate";
    /// "Replicate :label".
    pub const REPLICATE_HEADING: &str = "Replicate :label";
    /// "Replicated".
    pub const REPLICATED: &str = "Replicated";
    /// "Associate".
    pub const ASSOCIATE_LABEL: &str = "Associate";
    /// "Associate :label".
    pub const ASSOCIATE_HEADING: &str = "Associate :label";
    /// "Associated".
    pub const ASSOCIATED: &str = "Associated";
    /// "Dissociate".
    pub const DISSOCIATE_LABEL: &str = "Dissociate";
    /// "Dissociate :label".
    pub const DISSOCIATE_HEADING: &str = "Dissociate :label";
    /// "Dissociate selected records".
    pub const DISSOCIATE_BULK_HEADING: &str = "Dissociate selected records";
    /// "Dissociated".
    pub const DISSOCIATED: &str = "Dissociated";
    /// "Attach".
    pub const ATTACH_LABEL: &str = "Attach";
    /// "Attach :label".
    pub const ATTACH_HEADING: &str = "Attach :label";
    /// "Attached".
    pub const ATTACHED: &str = "Attached";
    /// "Detach".
    pub const DETACH_LABEL: &str = "Detach";
    /// "Detach :label".
    pub const DETACH_HEADING: &str = "Detach :label";
    /// "Detach selected records".
    pub const DETACH_BULK_HEADING: &str = "Detach selected records";
    /// "Detached".
    pub const DETACHED: &str = "Detached";

    /// `Delete :label` with the label filled in.
    pub fn with_label(text: &str, label: &str) -> String {
        text.replace(":label", label)
    }
}
