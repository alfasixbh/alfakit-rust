//! The prebuilt actions against the PHP package's fixtures: Create, Edit, View, Delete,
//! ForceDelete, Restore, Replicate (and the bulk ones), Associate, Dissociate, Attach, Detach.

mod common;

use alfakit::actions::ActionItem;
use alfakit::prelude::*;
use common::actions::{Builder, check};
use serde_json::json;

fn one(item: impl Into<ActionItem>) -> Vec<ActionItem> {
    vec![item.into()]
}

const CREATE: &[(&str, Builder)] = &[
    ("list page header: link to create page", |_| one(CreateAction::make())),
    ("with form: modal", |_| one(CreateAction::make().form(schema![TextInput::make("title").required()]))),
    ("run: creates", |_| one(CreateAction::make().form(schema![TextInput::make("title").required()]))),
    ("run: create another argument", |_| one(CreateAction::make().form(schema![TextInput::make("title").required()]))),
    ("createAnother(false)", |_| one(CreateAction::make().form(schema![TextInput::make("title")]).create_another(false))),
    ("createAnotherAction + preserveFormDataWhenCreatingAnother", |_| {
        one(CreateAction::make().form(schema![TextInput::make("title")]).create_another_action(|button| button.label("Save & next")).preserve_form_data_when_creating_another(json!(["title"])))
    }),
    ("run: mutateDataUsing + using", |_| {
        let action = CreateAction::make().form(schema![TextInput::make("title")]).mutate_form_data_using(|mut data| {
            data.insert("slug".into(), json!("mutated"));
            data
        });

        one(CreateAction::using(action, |call| {
            Box::pin(async move {
                let mut data = call.data.clone();
                let title = format!("{}!", data["title"].as_str().unwrap_or_default());
                data.insert("title".into(), json!(title));

                Ok(call.source.create(data).await?)
            })
        }))
    }),
    ("run: validation error", |_| one(CreateAction::make().form(schema![TextInput::make("title").required()]))),
    ("relation manager header (comments)", |_| one(CreateAction::make())),
    ("relation manager header (tags, BelongsToMany)", |_| one(CreateAction::make())),
];

const EDIT: &[(&str, Builder)] = &[
    ("table row: link to edit page", |_| one(EditAction::make())),
    ("view page header", |_| one(EditAction::make())),
    ("table row with form: modal filled from record", |_| one(EditAction::make().form(schema![TextInput::make("title")]))),
    ("run: saves", |_| one(EditAction::make().form(schema![TextInput::make("title")]))),
    ("run: mutateRecordDataUsing + mutateDataUsing + using", |_| {
        one(EditAction::make()
            .form(schema![TextInput::make("title")])
            .mutate_record_data_using(|mut data| {
                let title = format!("pre: {}", data["title"].as_str().unwrap_or_default());
                data.insert("title".into(), json!(title));
                data
            })
            .mutate_form_data_using(|mut data| {
                data.insert("slug".into(), json!("edited"));
                data
            }))
    }),
    ("relation manager row (comments)", |_| one(EditAction::make())),
    ("tags row edits pivot? ", |_| one(EditAction::make())),
    ("without offeredBeforeRecord: hidden without record", |_| vec![EditAction::make().into(), Action::make("other").into()]),
];

const VIEW: &[(&str, Builder)] = &[
    ("table row: link to view page", |_| one(ViewAction::make())),
    ("edit page header", |_| one(ViewAction::make())),
    ("row with infolist modal (relation manager)", |_| one(ViewAction::make())),
];

const DELETE: &[(&str, Builder)] = &[
    ("edit page header", |_| one(DeleteAction::make())),
    ("run from edit page: soft deletes, redirects to index", |_| one(DeleteAction::make())),
    ("table row", |_| one(DeleteAction::make())),
    ("run from table row", |_| one(DeleteAction::make())),
    ("hidden for trashed record (view page of trashed post)", |_| vec![DeleteAction::make().into(), RestoreAction::make().into(), ForceDeleteAction::make().into()]),
    ("customised", |_| one(DeleteAction::make().label("Remove").modal_heading("Remove post?").success_notification_title("Gone"))),
    ("relation manager row (comments)", |_| one(DeleteAction::make())),
];

const FORCE_DELETE: &[(&str, Builder)] = &[
    ("view page of trashed record", |_| one(ForceDeleteAction::make())),
    ("run", |_| one(ForceDeleteAction::make())),
    ("hidden on non-trashed", |_| vec![ForceDeleteAction::make().into(), Action::make("other").into()]),
];

const RESTORE: &[(&str, Builder)] = &[
    ("view page of trashed record", |_| one(RestoreAction::make())),
    ("run", |_| one(RestoreAction::make())),
    ("hidden on non-trashed", |_| vec![RestoreAction::make().into(), Action::make("other").into()]),
];

const REPLICATE: &[(&str, Builder)] = &[
    ("table row", |_| one(ReplicateAction::make())),
    ("run: replicates", |_| one(ReplicateAction::excluding(["slug"]))),
    ("with form + hooks", |_| one(ReplicateAction::make().form(schema![TextInput::make("title")]))),
];

const DELETE_BULK: &[(&str, Builder)] = &[
    ("default", |_| one(DeleteBulkAction::make())),
    ("run", |_| one(DeleteBulkAction::make())),
    ("relation manager (comments)", |_| one(DeleteBulkAction::make())),
];

const FORCE_DELETE_BULK: &[(&str, Builder)] = &[("default", |_| one(ForceDeleteBulkAction::make())), ("run", |_| one(ForceDeleteBulkAction::make()))];

const RESTORE_BULK: &[(&str, Builder)] = &[("default", |_| one(RestoreBulkAction::make())), ("run", |_| one(RestoreBulkAction::make()))];

const ASSOCIATE: &[(&str, Builder)] = &[
    ("comments header", |_| one(AssociateAction::make())),
    ("options", |_| one(AssociateAction::multiple())),
    ("run", |_| one(AssociateAction::make())),
];

const DISSOCIATE: &[(&str, Builder)] = &[("comments row", |_| one(DissociateAction::make())), ("run", |_| one(DissociateAction::make()))];

const DISSOCIATE_BULK: &[(&str, Builder)] = &[("comments bulk", |_| one(DissociateBulkAction::make())), ("run", |_| one(DissociateBulkAction::make()))];

const ATTACH: &[(&str, Builder)] = &[
    ("tags header", |_| one(AttachAction::make())),
    ("options: preloadRecordSelect, multiple, recordSelectSearchColumns", |_| one(AttachAction::multiple())),
    ("run: attaches", |_| one(AttachAction::make())),
];

const DETACH: &[(&str, Builder)] = &[("tags row", |_| one(DetachAction::make())), ("run", |_| one(DetachAction::make()))];

const DETACH_BULK: &[(&str, Builder)] = &[("tags bulk", |_| one(DetachBulkAction::make())), ("run", |_| one(DetachBulkAction::make()))];

const UNDO: (&str, &str) = ("undoable delete", "undo is not ported");
const BEFORE_RECORD: (&str, &str) = ("offeredBeforeRecord", "offeredBeforeRecord() is not ported");

#[tokio::test]
async fn create_action() {
    check(
        "actions/CreateAction.json",
        CREATE,
        &[("custom page: model()", "custom pages are the pages agent's; on a page, an owner gives CreateAction its model")],
    )
    .await;
}

#[tokio::test]
async fn edit_action() {
    check("actions/EditAction.json", EDIT, &[BEFORE_RECORD]).await;
}

#[tokio::test]
async fn view_action() {
    check("actions/ViewAction.json", VIEW, &[("custom infolist in modal", "infolist entries are the infolists agent's")]).await;
}

#[tokio::test]
async fn delete_action() {
    check("actions/DeleteAction.json", DELETE, &[UNDO]).await;
}

#[tokio::test]
async fn force_delete_and_restore_actions() {
    check("actions/ForceDeleteAction.json", FORCE_DELETE, &[]).await;
    check("actions/RestoreAction.json", RESTORE, &[]).await;
}

#[tokio::test]
async fn replicate_action() {
    check("actions/ReplicateAction.json", REPLICATE, &[]).await;
}

#[tokio::test]
async fn bulk_actions() {
    check("actions/DeleteBulkAction.json", DELETE_BULK, &[]).await;
    check("actions/ForceDeleteBulkAction.json", FORCE_DELETE_BULK, &[]).await;
    check("actions/RestoreBulkAction.json", RESTORE_BULK, &[]).await;
}

#[tokio::test]
async fn relation_actions() {
    const SELECT: &str = "modal: the record Select's JSON (selectedLabels, searchDebounce, options loaded by search) is the forms agent's Select";
    check("actions/AssociateAction.json", ASSOCIATE, &[("comments header", SELECT), ("options", SELECT), ("run", SELECT)]).await;
    check("actions/DissociateAction.json", DISSOCIATE, &[]).await;
    check("actions/DissociateBulkAction.json", DISSOCIATE_BULK, &[]).await;
    check("actions/AttachAction.json", ATTACH, &[
        ("tags header", SELECT),
        ("options: preloadRecordSelect, multiple, recordSelectSearchColumns", SELECT),
        ("run: attaches", SELECT),
        ("with pivot form + recordSelect customised", "recordSelect()/recordSelectOptionsQuery(): AttachAction::with_pivot_form builds the select"),
        ("tableSelect", "ModalTableSelect is not ported"),
        ("allowDuplicates", "allowDuplicates() is not ported"),
    ])
    .await;
    check("actions/DetachAction.json", DETACH, &[]).await;
    check("actions/DetachBulkAction.json", DETACH_BULK, &[]).await;
}

#[test]
fn prebuilt_labels_follow_the_request_language() {
    let arabic = Scope::new("admin", PanelUser::default()).with_translator(alfakit::i18n::Translator::new("ar"));
    let english = Scope::new("admin", PanelUser::default());
    let label = |scope: &Scope| EditAction::make().label_for(&alfakit::actions::ActionContext::new(scope.clone()));

    assert_eq!(label(&english), "Edit");
    assert_eq!(label(&arabic), "تعديل");
}
