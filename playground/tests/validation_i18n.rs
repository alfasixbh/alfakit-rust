//! Validation messages follow the request's language: invalid forms submitted in Arabic
//! (`Accept-Language: ar`) answer Laravel Lang's Arabic lines (`required`, `max.string`,
//! `email`, `min.string`, `in`), naming the fields by their labels, on the registration page
//! and on a resource's create page. The expected lines are read from the data the crate
//! embeds (`crates/alfakit/lang/validation/ar.json`).

use std::collections::HashMap;

use alfakit::i18n::Translator;
use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// Laravel Lang's Arabic validation lines.
fn arabic() -> HashMap<String, String> {
    let path = format!(
        "{}/../crates/alfakit/lang/validation/ar.json",
        env!("CARGO_MANIFEST_DIR")
    );

    serde_json::from_str(&std::fs::read_to_string(path).expect("the Arabic lines")).expect("JSON")
}

fn fill(line: &str, pairs: &[(&str, &str)]) -> String {
    pairs.iter().fold(line.to_owned(), |line, (name, value)| {
        line.replace(&format!(":{name}"), value)
    })
}

/// The Inertia page of an HTML response (`<script data-page="app" type="application/json">`).
fn page(html: &str) -> Value {
    let start = html
        .find("type=\"application/json\">")
        .map(|index| index + "type=\"application/json\">".len())
        .expect("an Inertia page");
    let end = html[start..].find("</script>").expect("the end of the page data") + start;

    serde_json::from_str(&html[start..end]).expect("the page data is JSON")
}

/// An auth page's field label as PHP's pages give it, for a sentence (`auth.register.email`).
fn label(key: &str) -> String {
    Translator::new("ar").t(key, &[]).to_lowercase()
}

#[laravel::test]
async fn the_registration_page_answers_in_arabic(app: Application) {
    let ar = arabic();
    let shown = app.get("/admin/register").header("Accept-Language", "ar").await;
    let token = page(&shown.assert_ok().text())["props"]["page"]["token"]
        .as_str()
        .expect("a token")
        .to_owned();

    let invalid = app
        .post("/admin/_alfakit/actions")
        .header("Accept-Language", "ar")
        .from("/admin/register")
        .with_cookies_from(&shown)
        .json(json!({ "token": token, "action": "register", "data": { "name": "", "email": "not-an-email", "password": "short", "password_confirmation": "short" } }))
        .await;
    invalid.assert_redirect_back();

    let again = app
        .get("/admin/register")
        .header("Accept-Language", "ar")
        .with_cookies_from(&invalid)
        .await;
    let props = page(&again.assert_ok().text())["props"].clone();

    assert_eq!(props["alfakit"]["localization"]["code"], "ar");
    assert_eq!(
        props["errors"]["name"],
        fill(&ar["required"], &[("attribute", &label("auth.register.name"))])
    );
    assert_eq!(
        props["errors"]["email"],
        fill(&ar["email"], &[("attribute", &label("auth.register.email"))])
    );
    assert_eq!(
        props["errors"]["password"],
        fill(
            &ar["min.string"],
            &[("attribute", &label("auth.register.password")), ("min", "8")]
        )
    );
}

#[laravel::test]
async fn a_resource_form_answers_in_arabic(app: Application) {
    let ar = arabic();
    let user = create!(User::factory() { name: "Ada Admin", email: "ada@example.com" })
        .await
        .expect("a user");
    let shown = app
        .get("/admin/posts/create")
        .header("Accept-Language", "ar")
        .acting_as(&user)
        .await;
    let token = page(&shown.assert_ok().text())["props"]["page"]["token"]
        .as_str()
        .expect("a token")
        .to_owned();

    // Submits the create form, then reads the errors the page shows on the way back.
    let errors = async |data: Value| {
        let invalid = app
            .post("/admin/_alfakit/actions")
            .header("Accept-Language", "ar")
            .from("/admin/posts/create")
            .acting_as(&user)
            .with_cookies_from(&shown)
            .json(json!({ "token": token, "action": "create", "data": data }))
            .await;
        invalid.assert_redirect_back();

        let again = app
            .get("/admin/posts/create")
            .header("Accept-Language", "ar")
            .acting_as(&user)
            .with_cookies_from(&invalid)
            .await;

        page(&again.assert_ok().text())["props"]["errors"].clone()
    };

    // The labels are the developer's ("Title"); the sentences Arabic.
    let invalid = errors(json!({ "title": "a".repeat(121), "status": "nope" })).await;
    assert_eq!(
        invalid["title"],
        fill(&ar["max.string"], &[("attribute", "title"), ("max", "120")])
    );
    assert_eq!(invalid["status"], fill(&ar["in"], &[("attribute", "status")]));

    let empty = errors(json!({})).await;
    assert_eq!(empty["title"], fill(&ar["required"], &[("attribute", "title")]));
    assert_eq!(empty["status"], fill(&ar["required"], &[("attribute", "status")]));
}
