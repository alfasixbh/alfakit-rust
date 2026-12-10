//! Prebuilt actions: create, edit, view, delete, force-delete, restore and replicate records
//! (and the bulk versions), and associate, dissociate, attach and detach records of a relation
//! manager. They read labels, URLs, the form, the data source and authorisation from the
//! action's [`ActionOwner`](super::ActionOwner).

use std::sync::Arc;

use serde_json::{Map, Value};

use super::action::{Action, CreateAnother, Prebuilt};
use super::context::{ActionContext, RelationshipKind};
use super::lang::prebuilt::*;
use super::run::{ActionCall, ActionOutcome, Interrupt};
use crate::forms::{Form, Select};
use crate::record::Record;
use crate::resource::Ability;

fn owner_label(context: &ActionContext) -> String {
    context.model_label()
}

fn title_of(context: &ActionContext) -> String {
    context.record_title().unwrap_or_default()
}

/// The record a record action runs on.
fn require_record(call: &ActionCall) -> Result<Record, Interrupt> {
    call.record.clone().ok_or_else(|| Interrupt::Error(laravel::abort(404)))
}

/// After deleting the page's own record, go to the list.
fn leave_deleted_page(context: &ActionContext) -> Option<String> {
    let owner = context.owner.as_ref()?;
    let record = context.record.as_ref()?;

    (owner.page_record.as_ref() == Some(&record.key)).then(|| owner.page_url("index", None)).flatten()
}

/// Opens the create page, or creates a record in a modal (the action's form, or the
/// owner's when it has no create page).
pub struct CreateAction;

impl CreateAction {
    #[allow(clippy::new_ret_no_self)]
    /// The prebuilt action, configured like the PHP package's.
    pub fn make() -> Action {
        let mut action = Action::make("create")
            .label(|context: &ActionContext| with_label(context, CREATE_LABEL, &owner_label(context)))
            .color("primary")
            .button()
            .modal_heading(|context: &ActionContext| Some(with_label(context, CREATE_HEADING, &owner_label(context))))
            .modal_submit_action_label(CREATE_SUBMIT)
            .success_notification_title(CREATED)
            .authorize_ability(Ability::Create)
            .action(|call| {
                Box::pin(async move {
                    let data = call.data.clone();

                    match call.owner.as_ref().and_then(|owner| owner.relationship.clone()) {
                        Some(relationship) if relationship.kind == RelationshipKind::BelongsToMany => {
                            let key = call.source.create(data).await?;
                            relationship.attach(vec![key], Map::new()).await?;
                        }
                        Some(relationship) => {
                            let key = call.source.create(data).await?;
                            relationship.associate(vec![key]).await?;
                        }
                        None => {
                            call.source.create(data).await?;
                        }
                    }

                    Ok(ActionOutcome::default())
                })
            });

        action.prebuilt = Some(Prebuilt::Create);
        action.create_another = Some(CreateAnother { enabled: true, modify: None, preserve: None });
        action
    }

    /// Creates with the given model data: `using(|call| …)` returning the new key.
    pub fn using(action: Action, create: impl Fn(ActionCall) -> crate::source::BoxFuture<'static, Result<Value, Interrupt>> + Send + Sync + 'static) -> Action {
        let create = Arc::new(create);

        action.action(move |call| {
            let create = create.clone();
            Box::pin(async move {
                create(call).await?;
                Ok(ActionOutcome::default())
            })
        })
    }
}

/// Opens the edit page, or edits a record in a modal.
pub struct EditAction;

impl EditAction {
    #[allow(clippy::new_ret_no_self)]
    /// The prebuilt action, configured like the PHP package's.
    pub fn make() -> Action {
        let mut action = Action::make("edit")
            .label(t(EDIT_LABEL))
            .icon("alfakit::actions.edit")
            .color("primary")
            .modal_heading(|context: &ActionContext| Some(with_label(context, EDIT_HEADING, &title_of(context))))
            .modal_submit_action_label(EDIT_SUBMIT)
            .success_notification_title(SAVED)
            .authorize_ability(Ability::Update)
            .action(|call| {
                Box::pin(async move {
                    let record = require_record(&call)?;
                    call.source.update(record.key, call.data.clone()).await?;

                    Ok(ActionOutcome::default())
                })
            });

        action.prebuilt = Some(Prebuilt::Edit);
        action
    }
}

/// Opens the view page, or shows a record read-only in a modal.
pub struct ViewAction;

impl ViewAction {
    #[allow(clippy::new_ret_no_self)]
    /// The prebuilt action, configured like the PHP package's.
    pub fn make() -> Action {
        let mut action = Action::make("view")
            .label(t(VIEW_LABEL))
            .icon("alfakit::actions.view")
            .color("gray")
            .modal_heading(|context: &ActionContext| Some(with_label(context, VIEW_HEADING, &title_of(context))))
            .modal_submit_action(false)
            .modal_cancel_action_label(super::lang::CLOSE)
            .authorize_ability(Ability::View)
            .disabled_form();

        action.prebuilt = Some(Prebuilt::View);
        action
    }
}

/// Deletes a record after a confirmation; hidden for records in the trash.
pub struct DeleteAction;

impl DeleteAction {
    #[allow(clippy::new_ret_no_self)]
    /// The prebuilt action, configured like the PHP package's.
    pub fn make() -> Action {
        let mut action = Action::make("delete")
            .label(t(DELETE_LABEL))
            .icon("alfakit::actions.delete")
            .color("danger")
            .requires_confirmation()
            .modal_heading(|context: &ActionContext| Some(with_label(context, DELETE_HEADING, &title_of(context))))
            .modal_submit_action_label(DELETE_SUBMIT)
            .success_notification_title(DELETED)
            .authorize_ability(Ability::Delete)
            .framework_redirect_url(leave_deleted_page)
            .action(|call| {
                Box::pin(async move {
                    let record = require_record(&call)?;
                    call.source.delete(record.key).await?;

                    Ok(ActionOutcome::default())
                })
            });

        action.prebuilt = Some(Prebuilt::Delete);
        action
    }
}

/// Deletes a record in the trash for good; shown only for trashed records.
pub struct ForceDeleteAction;

impl ForceDeleteAction {
    #[allow(clippy::new_ret_no_self)]
    /// The prebuilt action, configured like the PHP package's.
    pub fn make() -> Action {
        let mut action = Action::make("forceDelete")
            .label(t(FORCE_DELETE_LABEL))
            .icon("alfakit::actions.force-delete")
            .color("danger")
            .requires_confirmation()
            .modal_heading(|context: &ActionContext| Some(with_label(context, FORCE_DELETE_HEADING, &title_of(context))))
            .modal_description(t_some(FORCE_DELETE_DESCRIPTION))
            .modal_submit_action_label(FORCE_DELETE_SUBMIT)
            .success_notification_title(FORCE_DELETED)
            .authorize_ability(Ability::ForceDelete)
            .framework_redirect_url(leave_deleted_page)
            .action(|call| {
                Box::pin(async move {
                    let record = require_record(&call)?;
                    call.source.force_delete(record.key).await?;

                    Ok(ActionOutcome::default())
                })
            });

        action.prebuilt = Some(Prebuilt::ForceDelete);
        action
    }
}

/// Restores a record from the trash; shown only for trashed records.
pub struct RestoreAction;

impl RestoreAction {
    #[allow(clippy::new_ret_no_self)]
    /// The prebuilt action, configured like the PHP package's.
    pub fn make() -> Action {
        let mut action = Action::make("restore")
            .label(t(RESTORE_LABEL))
            .icon("alfakit::actions.restore")
            .color("gray")
            .requires_confirmation()
            .modal_heading(|context: &ActionContext| Some(with_label(context, RESTORE_HEADING, &title_of(context))))
            .modal_submit_action_label(RESTORE_SUBMIT)
            .success_notification_title(RESTORED)
            .authorize_ability(Ability::Restore)
            .action(|call| {
                Box::pin(async move {
                    let record = require_record(&call)?;
                    call.source.restore(record.key).await?;

                    Ok(ActionOutcome::default())
                })
            });

        action.prebuilt = Some(Prebuilt::Restore);
        action
    }
}

/// Copies a record (without its key and timestamps, and the excluded attributes); a form's
/// data overrides the copy's attributes.
pub struct ReplicateAction;

impl ReplicateAction {
    #[allow(clippy::new_ret_no_self)]
    /// The prebuilt action, configured like the PHP package's.
    pub fn make() -> Action {
        Self::excluding(Vec::<String>::new())
    }

    /// A replicate action that leaves these attributes out of the copy.
    pub fn excluding(attributes: impl IntoIterator<Item = impl Into<String>>) -> Action {
        let excluded: Arc<Vec<String>> = Arc::new(attributes.into_iter().map(Into::into).collect());

        Action::make("replicate")
            .label(t(REPLICATE_LABEL))
            .icon("alfakit::actions.replicate")
            .color("gray")
            .requires_confirmation()
            .modal_heading(|context: &ActionContext| Some(with_label(context, REPLICATE_HEADING, &title_of(context))))
            .modal_submit_action_label(REPLICATE_SUBMIT)
            .success_notification_title(REPLICATED)
            .authorize_ability(Ability::Replicate)
            .action(move |call| {
                let excluded = excluded.clone();
                Box::pin(async move {
                    let record = require_record(&call)?;
                    call.source.replicate(record.key, excluded.to_vec(), call.data.clone()).await?;

                    Ok(ActionOutcome::default())
                })
            })
    }
}

/// A bulk action over every selected record.
fn bulk_each(name: &str, operation: impl Fn(Arc<dyn crate::DataSource>, Value) -> crate::source::BoxFuture<'static, laravel::Result<()>> + Send + Sync + 'static) -> Action {
    let operation = Arc::new(operation);

    Action::make(name).bulk().action(move |call| {
        let operation = operation.clone();
        Box::pin(async move {
            for record in &call.records {
                operation(call.source.clone(), record.key.clone()).await?;
            }

            Ok(ActionOutcome::default())
        })
    })
}

/// Deletes the selected records.
pub struct DeleteBulkAction;

impl DeleteBulkAction {
    #[allow(clippy::new_ret_no_self)]
    /// The prebuilt action, configured like the PHP package's.
    pub fn make() -> Action {
        bulk_each("delete", |source, key| Box::pin(async move { source.delete(key).await }))
            .label(t(DELETE_LABEL))
            .icon("alfakit::actions.delete")
            .color("danger")
            .requires_confirmation()
            .modal_heading(t_some(DELETE_BULK_HEADING))
            .modal_submit_action_label(DELETE_SUBMIT)
            .success_notification_title("actions.delete.bulk.notification")
            .authorize_ability(Ability::Delete)
    }
}

/// Deletes the selected records for good.
pub struct ForceDeleteBulkAction;

impl ForceDeleteBulkAction {
    #[allow(clippy::new_ret_no_self)]
    /// The prebuilt action, configured like the PHP package's.
    pub fn make() -> Action {
        bulk_each("forceDelete", |source, key| Box::pin(async move { source.force_delete(key).await }))
            .label(t(FORCE_DELETE_LABEL))
            .icon("alfakit::actions.force-delete")
            .color("danger")
            .requires_confirmation()
            .modal_heading(t_some(FORCE_DELETE_BULK_HEADING))
            .modal_description(t_some(FORCE_DELETE_DESCRIPTION))
            .modal_submit_action_label(FORCE_DELETE_SUBMIT)
            .success_notification_title("actions.force_delete.bulk.notification")
            .authorize_ability(Ability::ForceDelete)
    }
}

/// Restores the selected records from the trash.
pub struct RestoreBulkAction;

impl RestoreBulkAction {
    #[allow(clippy::new_ret_no_self)]
    /// The prebuilt action, configured like the PHP package's.
    pub fn make() -> Action {
        bulk_each("restore", |source, key| Box::pin(async move { source.restore(key).await }))
            .label(t(RESTORE_LABEL))
            .icon("alfakit::actions.restore")
            .color("gray")
            .requires_confirmation()
            .modal_heading(t_some(RESTORE_BULK_HEADING))
            .modal_submit_action_label(RESTORE_SUBMIT)
            .success_notification_title("actions.restore.bulk.notification")
            .authorize_ability(Ability::Restore)
    }
}

/// The relationship a relation manager action works on, or a 400.
fn relationship_of(call: &ActionCall, kind: RelationshipKind) -> Result<super::Relationship, Interrupt> {
    call.owner.as_ref().and_then(|owner| owner.relationship.clone()).filter(|relationship| relationship.kind == kind).ok_or_else(|| Interrupt::Error(laravel::abort(400)))
}

/// The keys chosen in a record select (`recordId`: one, or several).
fn chosen_keys(data: &Map<String, Value>) -> Vec<Value> {
    match data.get("recordId") {
        Some(Value::Array(keys)) => keys.iter().filter(|key| key.is_string() || key.is_number()).cloned().collect(),
        Some(key @ (Value::String(_) | Value::Number(_))) => vec![key.clone()],
        _ => Vec::new(),
    }
}

/// The record select of Associate/Attach, searchable like PHP's: searching goes through
/// `schema/options` and matches the relationship's options (the records not linked yet, loaded
/// with the relation manager), at most 50 of them, as PHP's `getSearchResultsUsing()` does.
fn record_select(context: &ActionContext, multiple: bool) -> Select {
    let options = context.owner.as_ref().and_then(|owner| owner.relationship.as_ref()).map(|relationship| relationship.options.clone()).unwrap_or_default();
    let label = crate::actions::text::label_from_name(&owner_label(context));
    let labels = options.clone();
    let select = Select::make("recordId")
        .label(label)
        .required()
        .searchable()
        .search_results_using(move |search| {
            let search = search.to_lowercase();
            options.iter().filter(|(_, label)| label.to_lowercase().contains(&search)).take(RECORD_SELECT_LIMIT).cloned().collect()
        })
        .option_label_using(move |value| labels.iter().find(|(key, _)| key_text(key) == key_text(value)).map(|(_, label)| label.clone()));

    if multiple { select.multiple() } else { select }
}

/// How many records the record select offers for a search (PHP's `limit(50)`).
const RECORD_SELECT_LIMIT: usize = 50;

/// Only options the select offered may be chosen.
fn check_offered(call: &ActionCall, keys: &[Value]) -> Result<(), Interrupt> {
    let offered: Vec<String> =
        call.owner.as_ref().and_then(|owner| owner.relationship.as_ref()).map(|relationship| relationship.options.iter().map(|(key, _)| key_text(key)).collect()).unwrap_or_default();

    if keys.is_empty() || keys.iter().any(|key| !offered.contains(&key_text(key))) {
        return Err(Interrupt::Error(laravel::abort(422)));
    }

    Ok(())
}

fn key_text(key: &Value) -> String {
    match key {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// Links existing records to the relation manager's parent (`HasMany`).
pub struct AssociateAction;

impl AssociateAction {
    #[allow(clippy::new_ret_no_self)]
    /// The prebuilt action, configured like the PHP package's.
    pub fn make() -> Action {
        Self::configured(false)
    }

    /// Several records at once.
    pub fn multiple() -> Action {
        Self::configured(true)
    }

    fn configured(multiple: bool) -> Action {
        Action::make("associate")
            .label(t(ASSOCIATE_LABEL))
            .color("gray")
            .icon("alfakit::actions.associate")
            .button()
            .modal_heading(|context: &ActionContext| Some(with_label(context, ASSOCIATE_HEADING, &owner_label(context))))
            .modal_submit_action_label(ASSOCIATE_SUBMIT)
            .success_notification_title(ASSOCIATED)
            .form_using(move |context| Form::new().schema(crate::schema![record_select(context, multiple)]))
            .action(|call| {
                Box::pin(async move {
                    let relationship = relationship_of(&call, RelationshipKind::HasMany)?;
                    let keys = chosen_keys(&call.data);
                    check_offered(&call, &keys)?;
                    relationship.associate(keys).await?;

                    Ok(ActionOutcome::default())
                })
            })
    }
}

/// Whether a database error is a `NOT NULL` violation (on every driver).
fn is_not_null_violation(error: &laravel::Error) -> bool {
    error.downcast_ref::<laravel::db::DatabaseError>().and_then(laravel::db::DatabaseError::as_server_error).is_some_and(|server| matches!(server.kind, laravel::db::ErrorKind::NotNullViolation))
}

/// Dissociates each record; returns how many could not be, because the foreign key is `NOT
/// NULL` (dissociating sets it to `NULL`). Other errors fail the action.
async fn dissociate_each(relationship: &super::context::Relationship, keys: Vec<Value>) -> laravel::Result<usize> {
    let mut failed = 0;

    for key in keys {
        match relationship.dissociate(vec![key]).await {
            Ok(()) => {}
            Err(error) if is_not_null_violation(&error) => failed += 1,
            Err(error) => return Err(error),
        }
    }

    Ok(failed)
}

/// A failure toast instead of the success one (`The record could not be processed.`), as for
/// a bulk action's failed records.
fn report_dissociate_failures(call: &ActionCall, failed: usize, total: usize) {
    if failed == 0 {
        return;
    }

    let notification = crate::notifications::Notification::make().title(super::lang::bulk_failed(&call.scope, failed, total));

    call.notify(if failed == total { notification.danger() } else { notification.warning() });
}

/// Unlinks a record from the relation manager's parent (`HasMany`).
pub struct DissociateAction;

impl DissociateAction {
    #[allow(clippy::new_ret_no_self)]
    /// The prebuilt action, configured like the PHP package's.
    pub fn make() -> Action {
        Action::make("dissociate")
            .label(t(DISSOCIATE_LABEL))
            .icon("alfakit::actions.dissociate")
            .color("danger")
            .requires_confirmation()
            .modal_heading(|context: &ActionContext| Some(with_label(context, DISSOCIATE_HEADING, &title_of(context))))
            .modal_submit_action_label(DISSOCIATE_SUBMIT)
            .success_notification_title(DISSOCIATED)
            .action(|call| {
                Box::pin(async move {
                    let relationship = relationship_of(&call, RelationshipKind::HasMany)?;
                    let record = require_record(&call)?;
                    let failed = dissociate_each(&relationship, vec![record.key]).await?;
                    report_dissociate_failures(&call, failed, 1);

                    Ok(ActionOutcome::default())
                })
            })
    }
}

/// Unlinks the selected records from the relation manager's parent (`HasMany`).
pub struct DissociateBulkAction;

impl DissociateBulkAction {
    #[allow(clippy::new_ret_no_self)]
    /// The prebuilt action, configured like the PHP package's.
    pub fn make() -> Action {
        Action::make("dissociate")
            .bulk()
            .label(t(DISSOCIATE_LABEL))
            .icon("alfakit::actions.dissociate")
            .color("danger")
            .requires_confirmation()
            .modal_heading(t_some(DISSOCIATE_BULK_HEADING))
            .modal_submit_action_label(DISSOCIATE_SUBMIT)
            .success_notification_title("actions.dissociate_bulk.notification")
            .action(|call| {
                Box::pin(async move {
                    let relationship = relationship_of(&call, RelationshipKind::HasMany)?;
                    let keys: Vec<Value> = call.records.iter().map(|record| record.key.clone()).collect();
                    let total = keys.len();
                    let failed = dissociate_each(&relationship, keys).await?;
                    report_dissociate_failures(&call, failed, total);

                    Ok(ActionOutcome::default())
                })
            })
    }
}

/// Attaches existing records to the relation manager's parent (`BelongsToMany`); the rest of
/// the form's data is saved on the pivot.
pub struct AttachAction;

impl AttachAction {
    #[allow(clippy::new_ret_no_self)]
    /// The prebuilt action, configured like the PHP package's.
    pub fn make() -> Action {
        Self::with_pivot_form(false, Vec::new)
    }

    /// Several records at once.
    pub fn multiple() -> Action {
        Self::with_pivot_form(true, Vec::new)
    }

    /// The record select followed by pivot fields: `with_pivot_form(false, || schema![TextInput::make("note")])`.
    pub fn with_pivot_form(multiple: bool, pivot: impl Fn() -> Vec<Box<dyn crate::Component>> + Send + Sync + 'static) -> Action {
        Action::make("attach")
            .label(t(ATTACH_LABEL))
            .color("gray")
            .icon("alfakit::actions.attach")
            .button()
            .modal_heading(|context: &ActionContext| Some(with_label(context, ATTACH_HEADING, &owner_label(context))))
            .modal_submit_action_label(ATTACH_SUBMIT)
            .success_notification_title(ATTACHED)
            .form_using(move |context| {
                let mut components: Vec<Box<dyn crate::Component>> = crate::schema![record_select(context, multiple)];
                components.extend(pivot());
                Form::new().schema(components)
            })
            .action(|call| {
                Box::pin(async move {
                    let relationship = relationship_of(&call, RelationshipKind::BelongsToMany)?;
                    let keys = chosen_keys(&call.data);
                    check_offered(&call, &keys)?;
                    let mut pivot = call.data.clone();
                    pivot.remove("recordId");
                    relationship.attach(keys, pivot).await?;

                    Ok(ActionOutcome::default())
                })
            })
    }
}

/// Detaches a record from the relation manager's parent (`BelongsToMany`).
pub struct DetachAction;

impl DetachAction {
    #[allow(clippy::new_ret_no_self)]
    /// The prebuilt action, configured like the PHP package's.
    pub fn make() -> Action {
        Action::make("detach")
            .label(t(DETACH_LABEL))
            .icon("alfakit::actions.detach")
            .color("danger")
            .requires_confirmation()
            .modal_heading(|context: &ActionContext| Some(with_label(context, DETACH_HEADING, &title_of(context))))
            .modal_submit_action_label(DETACH_SUBMIT)
            .success_notification_title(DETACHED)
            .action(|call| {
                Box::pin(async move {
                    let relationship = relationship_of(&call, RelationshipKind::BelongsToMany)?;
                    let record = require_record(&call)?;
                    relationship.detach(vec![record.key]).await?;

                    Ok(ActionOutcome::default())
                })
            })
    }
}

/// Detaches the selected records from the relation manager's parent (`BelongsToMany`).
pub struct DetachBulkAction;

impl DetachBulkAction {
    #[allow(clippy::new_ret_no_self)]
    /// The prebuilt action, configured like the PHP package's.
    pub fn make() -> Action {
        Action::make("detach")
            .bulk()
            .label(t(DETACH_LABEL))
            .icon("unlink")
            .color("danger")
            .requires_confirmation()
            .modal_heading(t_some(DETACH_BULK_HEADING))
            .modal_submit_action_label(DETACH_SUBMIT)
            .success_notification_title("actions.detach_bulk.notification")
            .action(|call| {
                Box::pin(async move {
                    let relationship = relationship_of(&call, RelationshipKind::BelongsToMany)?;
                    let keys = call.records.iter().map(|record| record.key.clone()).collect();
                    relationship.detach(keys).await?;

                    Ok(ActionOutcome::default())
                })
            })
    }
}

/// Opens the resource's create page (the first port's helper; prefer [`CreateAction`]).
pub fn create_action(model_label: &str, url: impl Into<String>) -> Action {
    Action::make("create").label(format!("New {model_label}")).color("primary").button().url(url.into())
}

/// Opens a record's edit page (the first port's helper; prefer [`EditAction`]).
pub fn edit_action(url: impl Fn(&Record) -> String + Send + Sync + 'static) -> Action {
    Action::make("edit").label("Edit").icon("pencil").color("primary").record_url(move |record| record.map(&url))
}

/// Deletes a record after a confirmation (the first port's helper; prefer [`DeleteAction`]).
pub fn delete_action() -> Action {
    DeleteAction::make()
}
