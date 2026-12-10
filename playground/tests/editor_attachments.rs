//! Images inserted in the rich and Markdown editors while editing: uploaded to
//! `_alfakit/uploads` (`tmp:` keys), then moved to the attachments disk (`public`) when the form
//! is saved, with the stored content pointing at their URLs.

use alfakit::source::DataSource;
use app::models::User;
use laravel::db::{self, Values};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// A 1×1 PNG.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

fn png() -> Vec<u8> {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bytes = Vec::new();
    let (mut buffer, mut bits) = (0_u32, 0);

    for character in PNG.bytes().filter(|character| *character != b'=') {
        let value = alphabet.iter().position(|known| *known == character).expect("base64") as u32;
        buffer = (buffer << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }

    bytes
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

#[laravel::test]
async fn editor_images_are_stored_on_the_attachments_disk(app: Application) {
    let public = storage::fake("public").expect("a fake public disk");
    let local = storage::fake("local").expect("a fake default disk");
    let user = create!(User::factory() { name: "Ada Admin", email: "ada@example.com" })
        .await
        .expect("a user");
    // Keys are not 1, 2… on a server database, whose sequences other tests have advanced.
    let item = db::table("showcase_items")
        .insert_get_id(Values::new().set("title", "Editors"), "id")
        .await
        .expect("an item");
    let edit = format!("/admin/showcase-items/{item}/edit");
    let shown = app.get(&edit).acting_as(&user).await;
    let token = page(&shown.assert_ok().text())["props"]["page"]["token"]
        .as_str()
        .expect("a token")
        .to_owned();

    let mut keys = Vec::new();
    for _ in 0..2 {
        let uploaded = app
            .post("/admin/_alfakit/uploads")
            .acting_as(&user)
            .with_cookies_from(&shown)
            .header("Accept", "application/json")
            .attach("file", Attachment::from_data(png(), "cover.png"))
            .await;
        let body: Value = serde_json::from_str(&uploaded.assert_ok().text()).expect("JSON");
        keys.push(body["key"].as_str().expect("a temporary key").to_owned());
    }
    let (rich, markdown) = (&keys[0], &keys[1]);

    app.post("/admin/_alfakit/actions")
        .from(&edit)
        .acting_as(&user)
        .with_cookies_from(&shown)
        .json(json!({
            "token": token,
            "action": "save",
            "data": {
                "title": "Editors",
                "body_html": format!("<p>Cover</p><img alt=\"cover.png\" src=\"{rich}\"><img src=\"tmp:01FORGED.png\">"),
                "body_markdown": format!("Cover ![cover]({markdown})"),
            },
        }))
        .await
        .assert_redirect();

    let saved = alfakit::source::TableSource::new("showcase_items")
        .find(json!(item), Vec::new())
        .await
        .expect("a query")
        .expect("the item");
    let html = saved.text("body_html").unwrap_or_default();
    let markdown_text = saved.text("body_markdown").unwrap_or_default();

    for (key, content) in [(rich, &html), (markdown, &markdown_text)] {
        let name = key.strip_prefix("tmp:").expect("a temporary key");
        let path = format!("editor/{name}");

        public.assert_exists(&path).await;
        assert!(
            content.contains(&format!("/storage/{path}")),
            "the stored URL of {path}: {content}"
        );
        local.assert_missing(&format!("alfakit-tmp/{name}")).await;
    }

    // The image of an unknown key is removed, so nothing points at a temporary file.
    assert!(
        !html.contains("tmp:") && !markdown_text.contains("tmp:"),
        "{html} / {markdown_text}"
    );
    assert!(
        html.starts_with("<p>Cover</p><img alt=\"cover.png\" src=\"http"),
        "{html}"
    );
    assert!(markdown_text.starts_with("Cover ![cover](http"), "{markdown_text}");
}
