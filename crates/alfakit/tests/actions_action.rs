//! `Action` against the PHP package's golden fixtures (`fixtures/actions/Action.json`).

mod common;

use alfakit::actions::{ActionItem, Interrupt};
use alfakit::prelude::*;
use common::actions::{App, Builder, check};
use serde_json::json;

fn one(action: Action) -> Vec<ActionItem> {
    vec![action.into()]
}

fn noop() -> Action {
    Action::make("go").action(|_| Box::pin(async { Ok(ActionOutcome::default()) }))
}

fn name_form() -> Vec<Box<dyn Component>> {
    schema![TextInput::make("name")]
}

const BUILDERS: &[(&str, Builder)] = &[
    ("default", |_| one(Action::make("go"))),
    ("with handler (hasAction)", |_| one(noop())),
    ("label", |_| one(Action::make("go").label("Go now"))),
    ("label closure", |_| one(Action::make("go").label(format!("Computed {}", "x".to_uppercase())))),
    ("hiddenLabel", |_| one(Action::make("go").icon("rocket").hidden_label())),
    ("labeledFrom", |_| one(Action::make("go").icon("rocket").labeled_from("md"))),
    ("icon + iconPosition after", |_| one(Action::make("go").icon("rocket").icon_after())),
    ("icon enum-ish heroicon alias", |_| one(Action::make("go").icon("heroicon-o-pencil"))),
    ("color danger", |_| one(Action::make("go").color("danger"))),
    ("color enum", |_| one(Action::make("go").color("success"))),
    ("color custom hex", |_| one(Action::make("go").color("#ff0000"))),
    ("button", |_| one(Action::make("go").button())),
    ("link", |_| one(Action::make("go").link())),
    ("ghost", |_| one(Action::make("go").ghost())),
    ("iconButton", |_| one(Action::make("go").icon("rocket").icon_button())),
    ("variant outline enum", |_| one(Action::make("go").variant("outline"))),
    ("outlined", |_| one(Action::make("go").button().outlined())),
    ("size sm", |_| one(Action::make("go").size("sm"))),
    ("size xl", |_| one(Action::make("go").size("xl"))),
    ("badge", |_| one(Action::make("go").badge(5))),
    ("badge trigger (no value)", |_| one(Action::make("go").badge_trigger())),
    ("badge + badgeColor closure", |_| {
        one(Action::make("go").badge(12).badge_color_using(|badge| if badge.as_i64().unwrap_or_default() > 10 { "danger".into() } else { "gray".into() }))
    }),
    ("tooltip", |_| one(Action::make("go").tooltip("Does the thing"))),
    ("keyBindings", |_| one(Action::make("go").key_bindings(["mod+g", "shift+g"]))),
    ("extraAttributes", |_| one(Action::make("go").extra_attributes(json!({ "class": "x", "data-test": "go" })))),
    ("extraAttributes merge", |_| one(Action::make("go").extra_attributes(json!({ "class": "a" })).extra_attributes(json!({ "data-x": "1" })))),
    ("sort order of two actions", |_| vec![Action::make("b").sort(2).into(), Action::make("a").sort(1).into()]),
    ("hidden", |_| vec![Action::make("go").hidden(true).into(), Action::make("other").into()]),
    ("visible false", |_| vec![Action::make("go").visible(false).into(), Action::make("other").into()]),
    ("visible closure", |_| one(Action::make("go").visible(|context: &ActionContext| context.scope.user.key == json!(1)))),
    ("disabled", |_| one(Action::make("go").disabled(true))),
    ("disabled closure", |_| one(noop().disabled(|_: &ActionContext| true))),
    ("url", |_| one(Action::make("go").url("https://example.com/docs"))),
    ("url new tab", |_| one(Action::make("go").url("https://example.com").open_url_in_new_tab())),
    ("openUrlInNewTab", |_| one(Action::make("go").url("/fx/posts").open_url_in_new_tab())),
    ("url closure", |_| one(Action::make("go").url("http://localhost/fx/posts"))),
    ("postToUrl", |_| one(Action::make("go").url("/fx/posts").post_to_url())),
    ("download", |_| one(Action::make("go").url("/files/report.csv").download())),
    ("url javascript: is sanitised?", |_| one(Action::make("go").url("javascript:alert(1)"))),
    ("requiresConfirmation (modal)", |_| one(noop().requires_confirmation())),
    ("requiresConfirmation closure false", |_| one(noop().requires_confirmation_when(|_: &ActionContext| false))),
    ("confirmation with color and icon", |_| one(noop().requires_confirmation().color("danger").icon("trash-2"))),
    ("modalHeading/Description/Icon/IconColor", |_| {
        one(noop().requires_confirmation().modal_heading("Really?").modal_description("This cannot be undone.").modal_icon("alert-triangle").modal_icon_color("warning"))
    }),
    ("modalWidth enum", |_| one(noop().form(name_form()).modal_width("5xl"))),
    ("modalWidth string", |_| one(noop().requires_confirmation().modal_width("sm"))),
    ("slideOver", |_| one(noop().form(name_form()).slide_over())),
    ("slideOver start", |_| one(noop().form(name_form()).slide_over().slide_over_from_start())),
    ("modalAlignment center", |_| one(noop().requires_confirmation().modal_alignment("center"))),
    ("modalFooterActionsAlignment end", |_| one(noop().requires_confirmation().modal_footer_actions_alignment("end"))),
    ("sticky header/footer", |_| one(noop().form(name_form()).sticky_modal_header().sticky_modal_footer())),
    ("modalClickThrough", |_| one(noop().requires_confirmation().modal_click_through())),
    ("window/overlay attributes", |_| {
        one(noop().requires_confirmation().extra_modal_window_attributes(json!({ "class": "w" })).extra_modal_overlay_attributes(json!({ "class": "o" })))
    }),
    ("modalAutofocus false, closeModalByClickingAway false, closeModalByEscaping false, modalCloseButton false", |_| {
        one(noop().requires_confirmation().modal_autofocus(false).close_modal_by_clicking_away(false).close_modal_by_escaping(false).modal_close_button(false))
    }),
    ("submit/cancel labels", |_| one(noop().requires_confirmation().modal_submit_action_label("Yes, do it").modal_cancel_action_label("No"))),
    ("modalSubmitAction false", |_| one(noop().requires_confirmation().modal_submit_action(false))),
    ("modalCancelAction false", |_| one(noop().requires_confirmation().modal_cancel_action(false))),
    ("modalHidden", |_| one(noop().form(name_form()).modal_hidden())),
    ("modalContent text + footer", |_| one(noop().modal_content_view("Plain content", Default::default()).modal_content_footer_html("<b>footer</b>"))),
    ("unsavedChangesAlert", |_| one(noop().form(name_form()).unsaved_changes_alert(true))),
    ("form in modal", |_| one(noop().form(schema![TextInput::make("name").required(), Toggle::make("notify")]))),
    ("schema() alias + fillForm", |_| one(noop().schema(name_form()).fill_form(json!({ "name": "prefilled" })))),
    ("fillForm closure from record (edit page)", |_| {
        one(noop().form(schema![TextInput::make("title")]).fill_form_using(|context| {
            let mut data = serde_json::Map::new();
            data.insert("title".into(), context.record.as_ref().and_then(|record| record.get("title").cloned()).unwrap_or_default());
            data
        }))
    }),
    ("disabledForm", |_| one(noop().form(name_form()).fill_form(json!({ "name": "x" })).disabled_form())),
    ("mountUsing", |_| {
        one(noop().form(name_form()).mount_using(|call| {
            Box::pin(async move {
                call.fill(json!({ "name": "mounted" }));
                Ok(())
            })
        }))
    }),
    ("mountUsing cancel -> {cancelled}", |_| {
        one(noop().requires_confirmation().mount_using(|call| {
            Box::pin(async move {
                call.notify(Notification::make().title("Nope").danger());
                Err(call.cancel())
            })
        }))
    }),
    ("extraModalFooterActions + makeModalSubmitAction", |_| {
        let action = noop().form(name_form());
        let another = action.make_modal_submit_action("another", json!({ "another": true })).label("Save & another");
        one(action.extra_modal_footer_actions([another, Action::make("help").url("https://example.com/help")]))
    }),
    ("nested modal action (registerModalActions) + child modal", |_| {
        let child = Action::make("child").requires_confirmation().overlay_parent_actions().cancel_parent_actions_on_close().action(|_| Box::pin(async { Ok(ActionOutcome::default()) }));
        one(noop().form(name_form()).register_modal_actions([child]))
    }),
    ("cancelParentActions on run", |_| {
        let child = Action::make("child").cancel_parent_actions().action(|_| Box::pin(async { Ok(ActionOutcome::default()) }));
        one(noop().requires_confirmation().register_modal_actions([child]))
    }),
    ("submitsModal arguments in footer", |_| {
        one(noop().requires_confirmation().extra_modal_footer_actions([Action::make("publish").submits_modal().arguments(json!({ "publish": true }))]))
    }),
    ("openDatabaseNotifications", |_| one(Action::make("go").open_database_notifications())),
    ("formId (submits a page form)", |_| one(Action::make("go").form_id("form"))),
    ("authorize false (hidden)", |_| vec![Action::make("go").authorize(false).into(), Action::make("other").into()]),
    ("authorize false + authorizationTooltip", |_| one(noop().authorize(false).authorization_tooltip().authorization_message("Admins only"))),
    ("authorize false + authorizationNotification (run)", |_| one(noop().authorize(false).authorization_notification().authorization_message("Admins only"))),
    ("run: handler returns nothing (redirect back + alfakitAction flash)", |_| one(noop())),
    ("run: successNotificationTitle", |_| one(noop().success_notification_title("Done!"))),
    ("run: successNotification custom", |_| one(noop().success_notification(Notification::make().title("Custom").body("Body").success()))),
    ("run: failureNotificationTitle after halt", |_| {
        one(Action::make("go").failure_notification_title("Failed!").action(|call| {
            Box::pin(async move {
                call.send_failure_notification();
                Err(call.halt())
            })
        }))
    }),
    ("run: failureNotification custom", |_| {
        one(Action::make("go").failure_notification(Notification::make().title("Custom failure").danger()).action(|call| {
            Box::pin(async move {
                call.send_failure_notification();
                Err(call.halt())
            })
        }))
    }),
    ("run: halt", |_| one(Action::make("go").action(|_| Box::pin(async { Err(Interrupt::Halt) })))),
    ("run: cancel", |_| one(Action::make("go").action(|_| Box::pin(async { Err(Interrupt::Cancel) })))),
    ("run: successRedirectUrl", |_| one(noop().success_redirect_url("/fx/posts"))),
    ("run: successRedirectUrl external is sanitised?", |_| one(noop().success_redirect_url("https://evil.example/x"))),
    ("run: handler returns redirect()", |_| {
        one(Action::make("go").action(|call| {
            Box::pin(async move {
                call.redirect("/fx/posts");
                Ok(ActionOutcome::default())
            })
        }))
    }),
    ("run: handler returns a download", |_| {
        one(Action::make("go").action(|call| {
            Box::pin(async move {
                call.download("report.csv", "application/octet-stream", b"a,b".to_vec());
                Ok(ActionOutcome::default())
            })
        }))
    }),
    ("run: closeModal false", |_| one(noop().requires_confirmation().close_modal(false))),
    ("run: replaceMountedAction", |_| {
        vec![
            Action::make("go")
                .requires_confirmation()
                .action(|call| {
                    Box::pin(async move {
                        call.replace_mounted_action("next", json!({ "step": 2 }));
                        Ok(ActionOutcome::default())
                    })
                })
                .into(),
            Action::make("next").requires_confirmation().action(|_| Box::pin(async { Ok(ActionOutcome::default()) })).into(),
        ]
    }),
    ("run: form validation error", |_| one(noop().form(schema![TextInput::make("name").required().max_length(3)]))),
    ("run: form data reaches handler, mutateFormDataUsing", |_| {
        one(Action::make("go")
            .form(name_form())
            .mutate_form_data_using(|mut data| {
                let name = data["name"].as_str().unwrap_or_default().to_uppercase();
                data.insert("name".into(), json!(name));
                data
            })
            .action(|call| {
                Box::pin(async move {
                    call.notify(Notification::make().title(format!("Got {}", call.data["name"].as_str().unwrap_or_default())));
                    Ok(ActionOutcome::default())
                })
            }))
    }),
    ("run: lifecycle hooks order", |_| one(noop().form(name_form()))),
    ("run: arguments", |_| {
        one(Action::make("go").action(|call| {
            Box::pin(async move {
                call.notify(Notification::make().title(serde_json::to_string(&call.arguments).unwrap_or_default()));
                Ok(ActionOutcome::default())
            })
        }))
    }),
    ("run: url action cannot be executed (400)", |_| one(Action::make("go").url("/fx/posts"))),
    ("requiresPasswordConfirmation modal", |_| one(noop().requires_password_confirmation(None))),
    ("closure injection: record, model, arguments on edit page", |_| {
        one(noop().label(|context: &ActionContext| format!("{} / Post", context.record.as_ref().and_then(|record| record.text("title")).unwrap_or_default())))
    }),
    ("recordTitle", |_| one(noop().requires_confirmation().modal_heading(|context: &ActionContext| context.record_title().map(|title| format!("Delete {title}"))))),
    ("record action (table row) with record key", |_| one(noop().requires_confirmation())),
    ("recordKey only", |_| one(Action::make("go"))),
    ("record + recordKey on a custom page", |app| {
        one(noop().record(app.post(2)).requires_confirmation().modal_heading(|context: &ActionContext| context.record.as_ref().and_then(|record| record.text("title")).map(|title| format!("About {title}"))))
    }),
    ("accessSelectedRecords on a header action", |_| one(noop().access_selected_records())),
    ("combined", |_| {
        one(noop()
            .label("Publish")
            .icon("send")
            .color("success")
            .button()
            .size("lg")
            .badge(3)
            .tooltip("Publish it")
            .key_bindings(["mod+p"])
            .extra_attributes(json!({ "data-x": 1 }))
            .form(schema![TextInput::make("note")])
            .modal_heading("Publish post")
            .modal_description("Goes live now")
            .modal_width("lg")
            .modal_submit_action_label("Publish")
            .slide_over()
            .sticky_modal_footer())
    }),
];

const SKIPPED: &[(&str, &str)] = &[
    ("modalContent components", "Text is a layout component the layout agent ports; modal_content() takes any Component"),
    ("wizard steps", "Wizard steps are not ported yet (forms/layout area)"),
    ("wizard startOnStep + skippableSteps", "Wizard steps are not ported yet (forms/layout area)"),
    ("authorize ability string (no policy -> allowed?)", "Gate abilities: Rust authorises through Resource::can (authorize_ability)"),
    ("run: rateLimit 1 per minute, 2 runs", "needs the application's cache store; checked through the endpoint in the browser run"),
    ("run: rateLimit custom notification title", "needs the application's cache store"),
    ("run: rateLimitedNotification custom", "needs the application's cache store"),
    ("run: requiresPasswordConfirmation without password", "needs the application's cache store (password throttle)"),
    ("run: requiresPasswordConfirmation wrong password", "needs the application's cache store (password throttle)"),
    ("run: requiresPasswordConfirmation right password, remember 5 min", "needs the application's cache store and a session"),
    ("run: databaseTransaction rolls back on exception", "databaseTransaction() is not ported: handlers use the global query builder"),
    ("undoable custom undo (run + undo token)", "undo is not ported"),
    ("undoable schema skipConfirmationWhenUndoable", "undo is not ported"),
    ("run: undoStrategy snapshot + undoTrackedAttributes on edit page", "undo is not ported"),
    ("run: undoUsing + undoData", "undo is not ported"),
    ("model() on custom page", "model(): a Rust action reads its owner's labels (ActionOwner)"),
    ("modal hooks beforeFormFilled/afterFormFilled + modifyFormUsing", "beforeFormFilled/afterFormFilled/modifyFormUsing are plain code in Rust (build the form per request)"),
];

#[tokio::test]
async fn actions_match_the_php_fixtures() {
    let _ = App::new(false);
    check("actions/Action.json", BUILDERS, SKIPPED).await;
}

/// `run: lifecycle hooks order`: the hooks and the handler run in PHP's order.
#[tokio::test]
async fn hooks_run_in_order() {
    use std::sync::{Arc, Mutex};

    let order = Arc::new(Mutex::new(Vec::<&str>::new()));
    let hook = |name: &'static str, order: Arc<Mutex<Vec<&'static str>>>| {
        move |_call: ActionCall| -> alfakit::source::BoxFuture<'static, Result<(), Interrupt>> {
            order.lock().unwrap().push(name);
            Box::pin(async { Ok(()) })
        }
    };
    let handler_order = order.clone();
    let action = Action::make("go")
        .form(name_form())
        .before(hook("before", order.clone()))
        .before_form_validated(hook("beforeFormValidated", order.clone()))
        .after_form_validated(hook("afterFormValidated", order.clone()))
        .after(hook("after", order.clone()))
        .action(move |_| {
            handler_order.lock().unwrap().push("action");
            Box::pin(async { Ok(ActionOutcome::default()) })
        });
    let request = alfakit::actions::RunRequest { data: json!({ "name": "x" }).as_object().cloned().unwrap(), ..Default::default() };
    let outcome = alfakit::actions::execute(&[action], ActionContext::new(common::actions::scope()), request, &Default::default()).await.unwrap();

    assert_eq!(outcome.status, alfakit::actions::RunStatus::Success);
    assert_eq!(*order.lock().unwrap(), ["beforeFormValidated", "afterFormValidated", "before", "action", "after"]);
}

/// A nested action runs only while its parent may: a hidden or unauthorised parent refuses
/// its modal actions too.
#[tokio::test]
async fn nested_actions_of_a_refused_parent_are_refused() {
    use alfakit::actions::{ActionItem, find};

    for parent in [noop().hidden(true), noop().authorize(false)] {
        let items: Vec<ActionItem> = vec![parent.register_modal_actions([Action::make("child").action(|_| Box::pin(async { Ok(ActionOutcome::default()) }))]).into()];
        let chain = find(&items, "go>child").unwrap();
        let result = alfakit::actions::execute(&chain, ActionContext::new(common::actions::scope()), Default::default(), &Default::default()).await;

        assert!(result.is_err(), "the child of a refused parent ran");
    }

    // Actions of a hidden group can't be named.
    let items: Vec<ActionItem> = vec![ActionGroup::make([noop()]).hidden(true).into()];
    assert!(find(&items, "go").is_none());
}

/// A bulk action with an ability runs only on the records the owner allows, and says how
/// many it skipped.
#[tokio::test]
async fn bulk_actions_authorise_each_record() {
    use std::sync::Arc;

    let app = App::new(false);
    let mut owner = (*app.posts_owner(None)).clone();
    owner.can = Some(Arc::new(|_ability, scope: Scope| Box::pin(async move { scope.record.as_ref().is_none_or(|record| record.key != json!(1)) })));
    let context = ActionContext::new(common::actions::scope()).with_owner(Some(Arc::new(owner)));
    let request = alfakit::actions::RunRequest { records: app.posts.snapshot(), ..Default::default() };
    let env = alfakit::actions::RunEnv::default();
    let outcome = alfakit::actions::execute(&[DeleteBulkAction::make()], context, request, &env).await.unwrap();

    assert_eq!(outcome.status, alfakit::actions::RunStatus::Success);
    assert_eq!(app.posts.snapshot().iter().map(|record| record.get("deleted_at").is_some_and(|deleted| !deleted.is_null())).collect::<Vec<_>>(), [false, true]);
    assert!(env.notifications.all().iter().any(|toast| toast["title"] == "1 selected record was skipped because you are not allowed to change it."));
}
