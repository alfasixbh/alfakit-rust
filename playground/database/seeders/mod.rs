mod demo;

use laravel::db::{self, Values, seeder};
use laravel::model::create;

use crate::models::User;

pub use demo::{POSTS as DEMO_POSTS, demo};

/// The panel's sign-in for local testing: admin@example.com / password.
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    let admin = create!(User::factory() {
        name: "Ada Admin",
        email: "admin@example.com",
    })
    .await?;

    // Authors of the posts (users 2 and 3), for the table's relationship column and filter.
    for (name, email) in [("Bob Writer", "bob@example.com"), ("Cy Editor", "cy@example.com")] {
        create!(User::factory() { name: name, email: email }).await?;
    }

    alfakit::notifications::Notification::make()
        .title("Welcome to the panel")
        .body("Notifications sent with send_to_database() show up here.")
        .info()
        .actions([alfakit::notifications::NotificationAction::make("posts")
            .label("Open posts")
            .url("/admin/posts")
            .mark_as_read()])
        .send_to_database(admin.id)
        .await?;

    let statuses = ["draft", "review", "published"];

    for number in 1..=12_i64 {
        db::table("posts")
            .insert(
                Values::new()
                    .set("title", format!("Post {number}"))
                    .set("body", format!("Body of post {number}."))
                    .set("status", statuses[(number as usize) % 3])
                    .set("is_featured", number % 4 == 0)
                    .set("author_id", if number % 5 == 0 { None } else { Some(2 + number % 2) })
                    .set("created_at", laravel::now())
                    .set("updated_at", laravel::now()),
            )
            .await?;
    }

    // Comments (has-many) and tags (belongs-to-many) for the posts' relation managers.
    for (post, body) in [
        (1_i64, "First!"),
        (1, "Thanks for writing this."),
        (2, "Looking forward to the review."),
    ] {
        db::table("comments")
            .insert(
                Values::new()
                    .set("post_id", post)
                    .set("body", body)
                    .set("created_at", laravel::now())
                    .set("updated_at", laravel::now()),
            )
            .await?;
    }

    for name in ["php", "rust", "laravel"] {
        db::table("tags")
            .insert(
                Values::new()
                    .set("name", name)
                    .set("created_at", laravel::now())
                    .set("updated_at", laravel::now()),
            )
            .await?;
    }

    db::table("post_tag")
        .insert(
            Values::new()
                .set("post_id", 1_i64)
                .set("tag_id", 2_i64)
                .set("note", "main"),
        )
        .await?;

    for name in ["News", "Guides", "Releases"] {
        db::table("categories")
            .insert(
                Values::new()
                    .set("name", name)
                    .set("created_at", laravel::now())
                    .set("updated_at", laravel::now()),
            )
            .await?;
    }

    db::table("showcase_items")
        .insert(
            Values::new()
                .set("title", "First item")
                .set("slug", "first-item")
                .set("category_id", 1_i64)
                .set("status", "draft")
                .set("tags", "[\"php\",\"rust\"]")
                .set("is_active", true)
                .set("published_on", "2026-01-10")
                .set("amount", "12.50")
                .set("rating", 40.0)
                .set("keywords", "[\"alpha\",\"beta\"]")
                .set("meta", "{\"seo\":\"yes\"}")
                .set("created_at", laravel::now())
                .set("updated_at", laravel::now()),
        )
        .await?;

    Ok(())
}
