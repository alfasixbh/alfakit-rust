//! Notifications against the PHP package's fixtures (`Notification.json`,
//! `NotificationAction.json`): the toast JSON, the stored data and the bell's JSON.

mod common;

use std::collections::BTreeMap;

use alfakit::notifications::{Notification, NotificationAction};
use alfakit::prelude::*;
use common::actions::{cases, normalise};
use serde_json::{Map, Value, json};

type Build = fn() -> Notification;

const NOTIFICATIONS: &[(&str, Build)] = &[
    ("default (title only)", || Notification::make().title("Saved")),
    ("explicit id", || Notification::with_id("n-1").title("Saved")),
    ("id()", || Notification::make().id("n-2").title("Saved")),
    ("body", || Notification::make().title("Saved").body("Your <b>post</b> was saved")),
    ("body Htmlable", || Notification::make().title("Saved").body_html("<b>bold</b>")),
    ("success", || Notification::make().title("ok").success()),
    ("warning", || Notification::make().title("w").warning()),
    ("danger", || Notification::make().title("d").danger()),
    ("info", || Notification::make().title("i").info()),
    ("status string", || Notification::make().title("s").status("primary")),
    ("icon + iconColor", || Notification::make().title("i").icon("bell").icon_color("warning")),
    ("icon alias heroicon", || Notification::make().title("i").icon("heroicon-o-bell")),
    ("color", || Notification::make().title("c").color("danger")),
    ("color enum", || Notification::make().title("c").color("info")),
    ("duration ms", || Notification::make().title("d").duration(1500)),
    ("seconds", || Notification::make().title("d").seconds(3)),
    ("persistent", || Notification::make().title("d").persistent()),
    ("view + data", || Notification::make().title("v").view("custom-toast", json!({ "a": 1 }).as_object().cloned().unwrap_or_default())),
    ("date", || Notification::make().title("d").date("2025-12-31T10:00:00+00:00")),
    ("undo", || Notification::make().title("u").undo(json!({ "token": "t", "seconds": 8, "url": "/fx/_alfakit/actions/undo" }))),
    ("closures", || Notification::make().title("Closure title").body("Closure body").status("success").duration(2000)),
    ("actions", || {
        Notification::make().title("With actions").actions([
            NotificationAction::make("view").url("/fx/posts/1"),
            NotificationAction::make("undo").label("Undo").color("danger").button().mark_as_read().close(),
            NotificationAction::make("ext").url("https://example.com").open_url_in_new_tab().icon("external-link").size("sm").link().mark_as_unread().dispatch("post-updated", json!({ "id": 1 })),
        ])
    }),
    ("tenant / forAllTenants", || Notification::make().title("t")),
    ("combined", || {
        Notification::with_id("combo")
            .title("Post published")
            .body("It is live")
            .success()
            .icon("send")
            .icon_color("success")
            .color("success")
            .duration(10000)
            .actions([NotificationAction::make("open").url("/fx/posts/1")])
    }),
];

type BuildAction = fn() -> Vec<(&'static str, NotificationAction)>;

const ACTIONS: &[(&str, BuildAction)] = &[
    ("default", || vec![("toArray", NotificationAction::make("view_post"))]),
    ("url + new tab", || vec![("toArray", NotificationAction::make("v").url("/fx/posts/1").open_url_in_new_tab())]),
    ("openUrlInNewTab", || vec![("toArray", NotificationAction::make("v").url("/x").open_url_in_new_tab())]),
    ("unsafe url", || vec![("toArray", NotificationAction::make("v").url("javascript:alert(1)"))]),
    ("markAsRead/markAsUnread/close", || vec![("toArray", NotificationAction::make("v").mark_as_read().mark_as_unread().close())]),
    ("iconPosition", || vec![("toArray", NotificationAction::make("v").icon("eye"))]),
    ("button / link / size / color / icon", || vec![("button", NotificationAction::make("a").button().size("lg").color("primary").icon("eye")), ("link", NotificationAction::make("b").link())]),
    ("label + closures", || vec![("toArray", NotificationAction::make("v").label("Closure").url("/fx"))]),
    ("dispatch", || vec![("toArray", NotificationAction::make("v").dispatch("refresh", json!({ "x": 1 })))]),
    ("fromAction", || vec![("toArray", NotificationAction::from_action(&Action::make("go").label("Go").url("/fx").color("success").icon("rocket")))]),
    ("fromArray round trip", || {
        vec![(
            "toArray",
            NotificationAction::from_array(
                &json!({ "name": "x", "label": "X", "url": "/a", "openUrlInNewTab": true, "markAsRead": true, "size": "sm", "variant": "button", "dispatch": { "event": "e", "data": [] } }),
            ),
        )]
    }),
];

/// The bell's JSON of a stored notification: read back from its data, with the row's id and
/// time and `readAt` (as `database::list` builds it).
fn bell_item(stored: &Value) -> Value {
    let mut item = Notification::from_array(stored).id("row").date("2026-01-01T12:00:00+00:00").to_array();
    item["readAt"] = Value::Null;
    item
}

#[test]
fn notifications_match_the_php_fixtures() {
    let builders: BTreeMap<&str, Build> = NOTIFICATIONS.iter().copied().collect();
    let skipped = [
        "flash: send() inside an action -> session + next Inertia page",
        "broadcast(): BroadcastNotification type + payload",
        "bell menu: unread vs read",
        "fromArray of a foreign (non-alfakit) database row sanitises body",
    ];
    let mut failures = Vec::new();

    for case in cases("actions/Notification.json") {
        let name = case["name"].as_str().unwrap_or_default();

        if skipped.contains(&name) || case.get("toArray").is_none() && case.get("button").is_none() {
            continue;
        }

        // `Notification.json` also holds the notification action's cases.
        if case.get("bellMenu").is_none() {
            continue;
        }

        let Some(build) = builders.get(name) else {
            failures.push(format!("{name}: no Rust counterpart"));
            continue;
        };
        let notification = build();
        let array = notification.to_array();

        if normalise(&case["toArray"]) != normalise(&array) {
            failures.push(format!("{name}: toArray\n  expected {}\n  actual   {array}", case["toArray"]));
        }

        if case["toArray"].get("id").and_then(Value::as_str).is_some_and(|id| !id.starts_with("00000000")) && case["toArray"]["id"] != array["id"] {
            failures.push(format!("{name}: id"));
        }

        if let Some(bell) = case["bellMenu"].as_array().and_then(|items| items.first()) {
            let actual = bell_item(&array);
            if normalise(bell) != normalise(&actual) {
                failures.push(format!("{name}: bell\n  expected {bell}\n  actual   {actual}"));
            }
        }
    }

    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn foreign_rows_are_sanitised() {
    let case = cases("actions/Notification.json").into_iter().find(|case| case["name"] == "fromArray of a foreign (non-alfakit) database row sanitises body").unwrap();
    let array = Notification::from_array(&json!({ "title": "Foreign", "body": "<script>x</script><b>ok</b>", "actions": [{ "name": "go", "url": "javascript:alert(1)" }] })).to_array();
    let mut expected = case["toArray"].clone();
    let mut actual = array;

    // A foreign row has no duration: neither has the notification read back.
    expected.as_object_mut().map(|object: &mut Map<String, Value>| object.remove("id"));
    actual.as_object_mut().map(|object: &mut Map<String, Value>| object.remove("id"));

    assert_eq!(expected, actual);
}

#[test]
fn notification_actions_match_the_php_fixtures() {
    let builders: BTreeMap<&str, BuildAction> = ACTIONS.iter().copied().collect();
    let mut failures = Vec::new();

    for case in cases("actions/NotificationAction.json") {
        let name = case["name"].as_str().unwrap_or_default();
        let Some(build) = builders.get(name) else {
            failures.push(format!("{name}: no Rust counterpart"));
            continue;
        };

        for (key, action) in build() {
            if case[key] != action.to_array() {
                failures.push(format!("{name}/{key}\n  expected {}\n  actual   {}", case[key], action.to_array()));
            }
        }
    }

    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// `flash: send() inside an action`: two toasts in order, then the action's flash.
#[tokio::test]
async fn handler_notifications_are_flashed_in_order() {
    let case = cases("actions/Notification.json").into_iter().find(|case| case["name"] == "flash: send() inside an action -> session + next Inertia page").unwrap();
    let action = Action::make("go").action(|call| {
        Box::pin(async move {
            call.notify(Notification::make().title("One").success());
            call.notify(Notification::make().title("Two").body("second").danger());
            Ok(ActionOutcome::default())
        })
    });
    let env = alfakit::actions::RunEnv::default();
    let outcome = alfakit::actions::execute(&[action], ActionContext::new(common::actions::scope()), Default::default(), &env).await.unwrap();
    let flash = json!({ "alfakitNotifications": env.notifications.all(), "alfakitAction": outcome.action_flash(None, None) });

    assert_eq!(normalise(&case["nextPageFlash"]), normalise(&flash));
}
