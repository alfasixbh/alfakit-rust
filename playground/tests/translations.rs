//! The admin panel in Arabic: a browser that asks for Arabic (`Accept-Language: ar`) gets the
//! panel's text, the table's and infolist's texts and its dates in Arabic, right to left.

use app::models::User;
use laravel::db::{self, Values};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

/// The Inertia page of an HTML response (`<script data-page="app" type="application/json">`).
fn page(html: &str) -> Value {
    let start = html
        .find("type=\"application/json\">")
        .map(|index| index + "type=\"application/json\">".len())
        .expect("an Inertia page");
    let end = html[start..].find("</script>").expect("the end of the page data") + start;

    serde_json::from_str(&html[start..end]).expect("the page data is JSON")
}

/// A signed-in user and the key of the post it sees (keys are not 1 on a server database,
/// whose sequences other tests have advanced).
async fn signed_in(app: &Application) -> (User, i64) {
    app.travel_to(
        "2026-12-08T12:00:00Z"
            .parse::<laravel::time::Timestamp>()
            .expect("a time"),
    );

    let user = create!(User::factory() { name: "Ada Admin", email: "ada@example.com" })
        .await
        .expect("a user");

    let post = db::table("posts")
        .insert_get_id(
            Values::new()
                .set("title", "First post")
                .set("body", "Hello")
                .set("status", "draft")
                .set("is_featured", false)
                .set("created_at", "2026-03-02 22:30:00")
                .set("updated_at", "2026-12-05 12:00:00"),
            "id",
        )
        .await
        .expect("a post");

    (user, post)
}

#[laravel::test]
async fn the_list_page_is_arabic(app: Application) {
    let (user, _) = signed_in(&app).await;
    let response = app
        .get("/admin/posts")
        .header("Accept-Language", "ar")
        .acting_as(&user)
        .await;
    let page = page(&response.assert_ok().text());
    let props = &page["props"];
    let text = serde_json::to_string(&props["page"]).expect("the page as text");

    assert_eq!(props["alfakit"]["localization"]["code"], "ar");
    assert_eq!(props["alfakit"]["localization"]["direction"], "rtl");
    // The renderer's own strings and the server's: the table's search, empty state and
    // filters, and the prebuilt actions.
    assert_eq!(props["alfakit"]["translations"]["search"], "بحث");
    assert!(
        text.contains("\"searchPlaceholder\":\"بحث\""),
        "the table's search in Arabic"
    );
    assert!(text.contains("\"label\":\"إضافة post\""), "the create action in Arabic");
    assert!(text.contains("\"label\":\"تعديل\""), "the edit action in Arabic");
    // The table's dates: `M j, Y H:i` with Arabic month names (Carbon's `translatedFormat()`).
    assert!(text.contains("ديسمبر 5, 2026 12:00"), "an Arabic date in the table");
    assert!(!text.contains("Dec 5, 2026"), "no English date");
}

#[laravel::test]
async fn the_view_page_is_arabic(app: Application) {
    let (user, post) = signed_in(&app).await;
    let response = app
        .get(format!("/admin/posts/{post}"))
        .header("Accept-Language", "ar")
        .acting_as(&user)
        .await;
    let page = page(&response.assert_ok().text());
    let text = serde_json::to_string(&page["props"]["page"]).expect("the page as text");

    // `TextEntry::date_time()` (`M j, Y H:i`) in Arabic: the stored UTC date in the panel's UTC.
    assert!(text.contains("مارس 2, 2026 22:30"), "an Arabic date in the infolist");
    // The prebuilt actions' labels.
    assert!(text.contains("\"label\":\"حذف\""), "the delete action in Arabic");
}

#[laravel::test]
async fn english_stays_the_default(app: Application) {
    let (user, _) = signed_in(&app).await;
    let response = app
        .get("/admin/posts")
        .header("Accept-Language", "en-US")
        .acting_as(&user)
        .await;
    let page = page(&response.assert_ok().text());
    let text = serde_json::to_string(&page["props"]["page"]).expect("the page as text");

    assert_eq!(page["props"]["alfakit"]["localization"]["code"], "en");
    assert!(text.contains("Dec 5, 2026 12:00"), "an English date");
}
