//! Fixes from the 0.2.4 beta test, through the panel's HTTP endpoints:
//! - a searchable relationship filter (`SelectFilter::relationship().searchable()`, as
//!   `make:alfakit-resource --generate` writes it) searches its options through
//!   `_alfakit/schema/options?component=table.filters`;
//! - a row whose record the user may not update gets its editable cells disabled;
//! - a `has_wizard` create page says `wizard: true` on its form (buttons on the last step).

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

async fn post(title: &str, status: &str, author: Option<u64>) -> i64 {
    let mut values = Values::new()
        .set("title", title)
        .set("body", "Hello")
        .set("status", status)
        .set("is_featured", false);

    if let Some(author) = author {
        values = values.set("author_id", author as i64);
    }

    db::table("posts").insert_get_id(values, "id").await.expect("a post")
}

#[laravel::test]
async fn a_searchable_relationship_filter_searches_its_options(app: Application) {
    let ada = create!(User::factory() { name: "Ada Admin", email: "ada@example.com" })
        .await
        .expect("a user");
    let bob = create!(User::factory() { name: "Bob Writer", email: "bob@example.com" })
        .await
        .expect("a user");
    post("By Bob", "draft", Some(bob.id)).await;

    let list = app.get("/admin/posts").acting_as(&ada).await;
    let token = page(&list.assert_ok().text())["props"]["page"]["token"]
        .as_str()
        .expect("a token")
        .to_owned();
    let options = async |query: String| {
        app.get(format!(
            "/admin/_alfakit/schema/options?token={token}&component=table.filters&{query}"
        ))
        .acting_as(&ada)
        .with_cookies_from(&list)
        .header("Accept", "application/json")
        .await
    };

    let found = options("path=author.value&search=bob".to_owned()).await;
    let body: Value = serde_json::from_str(&found.assert_ok().text()).expect("JSON");
    assert_eq!(
        body,
        json!({ "options": [{ "value": bob.id.to_string(), "label": "Bob Writer" }] })
    );

    let labelled = options(format!("path=author.value&values[0]={}", ada.id)).await;
    let body: Value = serde_json::from_str(&labelled.assert_ok().text()).expect("JSON");
    assert_eq!(body, json!({ "labels": { ada.id.to_string(): "Ada Admin" } }));

    // A filter that doesn't search (status), or no filter at all, is not found.
    options("path=status.values&search=d".to_owned())
        .await
        .assert_not_found();
    options("path=nothing.value&search=d".to_owned())
        .await
        .assert_not_found();
}

#[laravel::test]
async fn editable_cells_are_disabled_where_the_user_may_not_update(app: Application) {
    let user = create!(User::factory() { name: "Ada Admin", email: "ada@example.com" })
        .await
        .expect("a user");
    // The playground's policy refuses Update for archived posts.
    let open = post("Open", "draft", None).await;
    let archived = post("Old", "archived", None).await;

    let list = app.get("/admin/posts").acting_as(&user).await;
    let rows = records(&page(&list.assert_ok().text())["props"]["page"]).expect("the table's records");
    let featured =
        |key: i64| rows.iter().find(|row| row["key"] == json!(key)).expect("a row")["cells"]["is_featured"].clone();

    assert_eq!(featured(archived)["disabled"], json!(true));
    assert!(featured(open).get("disabled").is_none(), "{}", featured(open));
}

#[laravel::test]
async fn a_wizard_create_page_says_so_on_its_form(app: Application) {
    let user = create!(User::factory() { name: "Ada Admin", email: "ada@example.com" })
        .await
        .expect("a user");
    let draft = post("Draft", "draft", None).await;

    let create = app.get("/admin/drafts/create").acting_as(&user).await;
    let form = page(&create.assert_ok().text())["props"]["page"]["content"][0].clone();
    assert_eq!(
        (form["type"].clone(), form["wizard"].clone()),
        (json!("Form"), json!(true)),
        "{form}"
    );

    // Its edit page (tabs) and other resources' pages keep their buttons on every step.
    for url in [format!("/admin/drafts/{draft}/edit"), "/admin/posts/create".to_owned()] {
        let shown = app.get(&url).acting_as(&user).await;
        let form = page(&shown.assert_ok().text())["props"]["page"]["content"][0].clone();
        assert!(form.get("wizard").is_none(), "{url}: {form}");
    }
}
