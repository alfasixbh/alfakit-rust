//! Resources as a user sees them:
//! - the nested comments of a post (`/admin/posts/{post}/comments`) are read through the comment
//!   resource's own source, so its relationships work (the `post.title` column), kept to the post
//!   in the URL, created with the post's key, and not in the sidebar;
//! - record actions follow each record's policy (an archived post is read-only).

use app::models::User;
use laravel::db::{self, Values};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// The Inertia page of an HTML response (`<script data-page="app" type="application/json">`).
fn page(html: &str) -> Value {
    let start = html
        .find("type=\"application/json\">")
        .map(|index| index + "type=\"application/json\">".len())
        .expect("an Inertia page");
    let end = html[start..].find("</script>").expect("the end of the page data") + start;

    serde_json::from_str(&html[start..end]).expect("the page data is JSON")
}

/// The first `records` list in a page.
fn records(value: &Value) -> Option<Vec<Value>> {
    match value {
        Value::Object(object) => match object.get("records") {
            Some(Value::Array(records)) => Some(records.clone()),
            _ => object.values().find_map(records),
        },
        Value::Array(items) => items.iter().find_map(records),
        _ => None,
    }
}

/// A post's key: inserted keys are not 1, 2… on a server database, whose sequences other tests
/// have advanced.
async fn post(title: &str, status: &str) -> i64 {
    db::table("posts")
        .insert_get_id(
            Values::new()
                .set("title", title)
                .set("body", "Hello")
                .set("status", status)
                .set("is_featured", false),
            "id",
        )
        .await
        .expect("a post")
}

/// A user, and two posts with a comment each.
async fn seeded() -> (User, i64, i64) {
    let user = create!(User::factory() { name: "Ada Admin", email: "ada@example.com" })
        .await
        .expect("a user");

    let first = post("First post", "draft").await;
    let second = post("Second post", "draft").await;

    for (post, body) in [(first, "On the first"), (second, "On the second")] {
        db::table("comments")
            .insert(Values::new().set("post_id", post).set("body", body))
            .await
            .expect("a comment");
    }

    (user, first, second)
}

#[laravel::test]
async fn nested_comments_use_their_own_relationships(app: Application) {
    let (user, first, _) = seeded().await;
    let response = app.get(format!("/admin/posts/{first}/comments")).acting_as(&user).await;
    let page = page(&response.assert_ok().text());
    let rows = records(&page["props"]["page"]).expect("the table's records");
    let text = serde_json::to_string(&rows).expect("the records as text");

    assert_eq!(rows.len(), 1, "only the post's comments: {text}");
    assert!(
        text.contains("On the first") && text.contains("First post"),
        "the post.title column: {text}"
    );

    // The sidebar has no item for the nested resource.
    let navigation = serde_json::to_string(&page["props"]["alfakit"]["navigation"]).expect("the navigation");
    assert!(
        navigation.contains("/admin/posts") && !navigation.contains("/admin/comments"),
        "{navigation}"
    );
}

#[laravel::test]
async fn a_nested_comment_is_created_under_the_post(app: Application) {
    let (user, _, second) = seeded().await;
    let create = format!("/admin/posts/{second}/comments/create");
    let shown = app.get(&create).acting_as(&user).await;
    let token = page(&shown.assert_ok().text())["props"]["page"]["token"]
        .as_str()
        .expect("a token")
        .to_owned();

    app.post("/admin/_alfakit/actions")
        .from(&create)
        .acting_as(&user)
        .with_cookies_from(&shown)
        .json(json!({ "token": token, "action": "create", "data": { "body": "Nested" } }))
        .await
        .assert_redirect();

    let created = db::table("comments")
        .filter(laravel::db::col("body").eq("Nested"))
        .count()
        .await
        .expect("a count");
    let under_post = db::table("comments")
        .filter(laravel::db::col("body").eq("Nested"))
        .filter(laravel::db::col("post_id").eq(second))
        .count()
        .await
        .expect("a count");
    assert_eq!((created, under_post), (1, 1));
}

/// The names of the record actions of a row (in groups too).
fn action_names(row: &Value) -> Vec<String> {
    fn collect(value: &Value, out: &mut Vec<String>) {
        match value {
            Value::Object(object) => {
                if let Some(Value::String(name)) = object.get("name") {
                    out.push(name.clone());
                }
                object.values().for_each(|value| collect(value, out));
            }
            Value::Array(items) => items.iter().for_each(|value| collect(value, out)),
            _ => {}
        }
    }

    let mut out = Vec::new();
    collect(&row["actions"], &mut out);
    out
}

#[laravel::test]
async fn record_actions_follow_each_records_policy(app: Application) {
    let user = create!(User::factory() { name: "Ada Admin", email: "ada@example.com" })
        .await
        .expect("a user");

    // The old post is archived: the playground's policy refuses Update and Delete for it.
    let open_post = post("Open", "draft").await;
    let archived = post("Old", "archived").await;

    let list = app.get("/admin/posts").acting_as(&user).await;
    let list_page = page(&list.assert_ok().text());
    let rows = records(&list_page["props"]["page"]).expect("the table's records");
    let row = |key: i64| rows.iter().find(|row| row["key"] == json!(key)).expect("a row").clone();

    let (open, old) = (action_names(&row(open_post)), action_names(&row(archived)));
    assert!(
        open.contains(&"edit".to_owned()) && open.contains(&"delete".to_owned()),
        "{open:?}"
    );
    assert!(
        !old.contains(&"edit".to_owned()) && !old.contains(&"delete".to_owned()),
        "{old:?}"
    );
    assert!(
        old.contains(&"view".to_owned()) && old.contains(&"replicate".to_owned()),
        "{old:?}"
    );

    // The view page has no Edit link for it, and its edit page is refused.
    let view = app.get(format!("/admin/posts/{archived}")).acting_as(&user).await;
    let header =
        serde_json::to_string(&page(&view.assert_ok().text())["props"]["page"]["headerActions"]).expect("text");
    assert!(!header.contains("\"name\":\"edit\""), "{header}");
    app.get(format!("/admin/posts/{archived}/edit"))
        .acting_as(&user)
        .await
        .assert_forbidden();

    // Running a row's action: refused for the archived post, allowed for the open one.
    let token = list_page["props"]["page"]["token"]
        .as_str()
        .expect("a token")
        .to_owned();
    let run = async |record: i64| {
        app.post("/admin/_alfakit/actions")
            .from("/admin/posts")
            .acting_as(&user)
            .with_cookies_from(&list)
            .header("Accept", "application/json")
            .json(json!({ "token": token, "component": "table", "action": "delete", "record": record }))
            .await
            .status()
            .as_u16()
    };
    assert_eq!(run(archived).await, 403);
    assert!(run(open_post).await < 400);
    assert_eq!(
        db::table("posts")
            .filter(laravel::db::col("title").eq("Old"))
            .count()
            .await
            .expect("a count"),
        1
    );
}
