//! The public demo (`DEMO.md`):
//! - the `demo` seeder fills every table and the shared account signs in with the password the
//!   login page shows;
//! - with `DEMO_MODE=true` the login page shows the shared sign-in, there is no registration,
//!   password reset or profile page, signed-in users see the minutes until the reset, and every
//!   page but the health check answers `503` while `demo:reset` runs;
//! - without it the panels are as before, and `demo:reset` refuses to run.

use app::demo;
use app::models::User;
use app::seeders;
use laravel::db;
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

fn slot(props: &Value, name: &str) -> String {
    props["alfakit"]["slots"][name][0]["html"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

fn demo_app() -> Application {
    app::testing::configure().with_env("DEMO_MODE", "true").create()
}

#[laravel::test]
async fn the_demo_seeder_fills_the_panel_and_the_shared_account_signs_in(app: Application) {
    app.seed(seeders::demo).await;

    assert_eq!(db::table("users").count().await.expect("users"), 10);
    assert_eq!(
        db::table("posts").count().await.expect("posts"),
        seeders::DEMO_POSTS as u64
    );
    assert!(db::table("comments").count().await.expect("comments") > 200);
    assert_eq!(db::table("tags").count().await.expect("tags"), 14);
    assert!(db::table("post_tag").count().await.expect("tags of posts") >= seeders::DEMO_POSTS as u64);
    assert_eq!(db::table("showcase_items").count().await.expect("items"), 24);
    assert_eq!(db::table("notifications").count().await.expect("notifications"), 3);

    for status in ["published", "review", "draft", "archived"] {
        assert!(
            db::table("posts")
                .filter(db::col("status").eq(status))
                .count()
                .await
                .expect("posts")
                > 0,
            "some posts are {status}"
        );
    }

    let shown = app.get("/admin/login").await;
    let token = page(&shown.assert_ok().text())["props"]["page"]["token"]
        .as_str()
        .expect("a token")
        .to_owned();

    let signed_in = app
        .post("/admin/_alfakit/actions")
        .from("/admin/login")
        .with_cookies_from(&shown)
        .json(json!({ "token": token, "action": "authenticate", "data": { "email": demo::EMAIL, "password": demo::PASSWORD, "remember": false } }))
        .await;

    app.get("/admin/posts").with_cookies_from(&signed_in).await.assert_ok();
}

#[laravel::test(app = demo_app)]
async fn the_demo_shows_its_sign_in_and_has_no_account_pages(app: Application) {
    let login = page(&app.get("/admin/login").await.assert_ok().text())["props"].clone();
    let hint = slot(&login, "auth.login.form.before");
    assert!(hint.contains(demo::EMAIL), "{hint}");
    assert!(hint.contains(demo::PASSWORD));

    let arabic = app.get("/admin/login").header("Accept-Language", "ar").await;
    assert!(slot(&page(&arabic.assert_ok().text())["props"], "auth.login.form.before").contains("العرض التجريبي"));

    // No such pages: guests are sent to sign in, and the login page links to neither.
    app.get("/admin/register").await.assert_redirect_to("/admin/login");
    app.get("/admin/password-reset/request")
        .await
        .assert_redirect_to("/admin/login");
    let content = login["page"]["content"].to_string();
    assert!(
        !content.contains("/admin/register") && !content.contains("password-reset"),
        "{content}"
    );
    app.get("/").await.assert_redirect_to("/admin");

    let user = create!(User::factory() { name: "Dana Demo", email: demo::EMAIL })
        .await
        .expect("a user");
    app.get("/admin/profile").acting_as(&user).await.assert_not_found();

    let posts = page(&app.get("/admin/posts").acting_as(&user).await.assert_ok().text())["props"].clone();
    assert!(slot(&posts, "sidebar.footer").contains("The demo data resets in"));
    assert!(posts["alfakit"]["userMenu"].get("profileUrl").is_none());

    // While `demo:reset` runs (its flag is fresh), pages answer 503 and the health check 200.
    let flag = demo::maintenance_flag();
    std::fs::create_dir_all(flag.parent().expect("a directory")).expect("storage/framework");
    std::fs::write(&flag, b"").expect("the flag");
    let during = app.get("/admin/login").await;
    let health = app.get("/up").await;
    std::fs::remove_file(&flag).expect("the flag is removed");

    during.assert_status(503);
    assert!(during.text().contains("Back shortly"));
    health.assert_ok();
    app.get("/admin/login").await.assert_ok();
}

#[laravel::test]
async fn without_demo_mode_the_panels_are_unchanged(app: Application) {
    let login = page(&app.get("/admin/login").await.assert_ok().text())["props"].clone();
    assert!(slot(&login, "auth.login.form.before").is_empty());
    app.get("/admin/register").await.assert_ok();
    app.get("/admin/password-reset/request").await.assert_ok();

    app.command("demo:reset")
        .await
        .assert_failed()
        .assert_error_output_contains("DEMO_MODE=true");
}
