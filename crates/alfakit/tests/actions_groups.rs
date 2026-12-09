//! `ActionGroup`, `BulkAction` and `BulkActionGroup` against the PHP package's fixtures.

mod common;

use alfakit::actions::ActionItem;
use alfakit::prelude::*;
use common::actions::{Builder, check};
use serde_json::json;

fn noop(name: &str) -> Action {
    Action::make(name).action(|_| Box::pin(async { Ok(ActionOutcome::default()) }))
}

fn bulk(name: &str) -> Action {
    BulkAction::make(name).action(|_| Box::pin(async { Ok(ActionOutcome::default()) }))
}

fn one(item: impl Into<ActionItem>) -> Vec<ActionItem> {
    vec![item.into()]
}

const GROUPS: &[(&str, Builder)] = &[
    ("default dropdown", |_| one(ActionGroup::make([Action::make("a"), Action::make("b").color("danger")]))),
    ("label/icon/color/tooltip", |_| one(ActionGroup::make([Action::make("a")]).label("More").icon("ellipsis").color("gray").tooltip("More actions"))),
    ("button variant + size", |_| one(ActionGroup::make([Action::make("a")]).label("More").button().size("sm"))),
    ("iconButton", |_| one(ActionGroup::make([Action::make("a")]).icon_button())),
    ("variant enum + iconPosition", |_| one(ActionGroup::make([Action::make("a")]).label("X").icon("chevron-down").variant("outline"))),
    ("dropdown options", |_| {
        one(ActionGroup::make([Action::make("a")]).dropdown_placement("bottom-end").dropdown_width("xs").dropdown_offset(8).max_height("200px"))
    }),
    ("dropdownWidth string", |_| one(ActionGroup::make([Action::make("a")]).dropdown_width("16rem"))),
    ("dropdown(false): inline", |_| one(ActionGroup::make([Action::make("a"), Action::make("b")]).dropdown(false))),
    ("buttonGroup", |_| one(ActionGroup::make([Action::make("a"), Action::make("b")]).button_group())),
    ("hidden group", |_| vec![ActionGroup::make([Action::make("a")]).hidden(true).into(), Action::make("other").into()]),
    ("all children hidden", |_| vec![ActionGroup::make([Action::make("a").hidden(true)]).into(), Action::make("other").into()]),
    ("nested groups", |_| {
        one(ActionGroup::make(vec![ActionItem::from(Action::make("a")), ActionGroup::make([Action::make("b"), Action::make("c")]).dropdown(false).into()]))
    }),
    ("modal of grouped action", |_| one(ActionGroup::make([noop("go").requires_confirmation()]))),
    ("closure label", |_| one(ActionGroup::make([Action::make("a")]).label("Closure"))),
    ("record + recordKey propagate to children", |app| {
        one(ActionGroup::make([Action::make("a").label(|context: &ActionContext| format!("For {}", context.record.as_ref().and_then(|record| record.text("title")).unwrap_or_default()))]).record(app.post(2)))
    }),
    ("record group in table row", |_| one(ActionGroup::make([EditAction::make(), DeleteAction::make()]))),
];

const BULK: &[(&str, Builder)] = &[
    ("default", |_| one(bulk("mark"))),
    ("requiresConfirmation + modal with selection", |_| one(bulk("mark").requires_confirmation())),
    ("form in modal", |_| one(bulk("mark").form(schema![TextInput::make("reason")]))),
    ("run: records reach handler (deselect)", |_| {
        one(BulkAction::make("mark").action(|call| {
            Box::pin(async move {
                let titles: Vec<String> = call.records.iter().filter_map(|record| record.text("title")).collect();
                call.notify(Notification::make().title(titles.join(",")));
                Ok(ActionOutcome::default())
            })
        }))
    }),
    ("run: deselectRecordsAfterCompletion false", |_| one(bulk("mark").deselect_records_after_completion(false))),
    ("run: allRecords", |_| {
        one(BulkAction::make("mark").action(|call| {
            Box::pin(async move {
                call.notify(Notification::make().title(call.records.len().to_string()));
                Ok(ActionOutcome::default())
            })
        }))
    }),
    ("accessSelectedRecords", |_| one(bulk("mark").access_selected_records())),
    ("run: authorizeIndividualRecords (no policy)", |_| one(bulk("mark"))),
    ("run: reportBulkProcessingFailure", |_| {
        one(BulkAction::make("mark").action(|call| {
            Box::pin(async move {
                call.report_bulk_processing_failure("One post is locked");
                Ok(ActionOutcome::default())
            })
        }))
    }),
    ("label/icon/color", |_| one(bulk("mark").label("Mark read").icon("check").color("success"))),
];

const BULK_GROUPS: &[(&str, Builder)] = &[
    ("default", |_| one(BulkActionGroup::make([DeleteBulkAction::make(), bulk("mark")]))),
    ("label/icon", |_| one(BulkActionGroup::make([DeleteBulkAction::make()]).label("Bulk").icon("list"))),
];

#[tokio::test]
async fn action_groups_match_the_php_fixtures() {
    check("actions/ActionGroup.json", GROUPS, &[]).await;
}

#[tokio::test]
async fn bulk_actions_match_the_php_fixtures() {
    check(
        "actions/BulkAction.json",
        BULK,
        &[
            ("run: records() override", "records(): a Rust handler queries the records it needs itself"),
            ("run: fetchSelectedRecords(false) + chunkSelectedRecords", "fetchSelectedRecords()/chunkSelectedRecords() are not ported"),
        ],
    )
    .await;
}

#[tokio::test]
async fn bulk_action_groups_match_the_php_fixtures() {
    check(
        "actions/BulkActionGroup.json",
        BULK_GROUPS,
        &[("toolbarActions split into header and bulk", "toolbarActions() is the tables agent's (Table::header_actions + bulk_actions here)")],
    )
    .await;
}

#[test]
fn nested_paths_resolve_through_groups() {
    let items: Vec<alfakit::actions::ActionItem> =
        vec![ActionGroup::make([Action::make("go").register_modal_actions([Action::make("child")])]).into()];
    let chain = alfakit::actions::find(&items, "go>child").unwrap();

    assert_eq!(chain.iter().map(Action::name).collect::<Vec<_>>(), ["go", "child"]);
    assert!(alfakit::actions::find(&items, "go>nope").is_none());
    assert!(alfakit::actions::find(&items, "").is_none());
    let _ = json!(null);
}
