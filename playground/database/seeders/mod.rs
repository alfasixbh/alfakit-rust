use laravel::db::{self, Values, seeder};
use laravel::model::create;

use crate::models::User;

/// The panel's sign-in for local testing: admin@example.com / password.
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    create!(User::factory() {
        name: "Ada Admin",
        email: "admin@example.com",
    })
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
                    .set("created_at", laravel::now())
                    .set("updated_at", laravel::now()),
            )
            .await?;
    }

    for name in ["News", "Guides", "Releases"] {
        db::table("categories").insert(Values::new().set("name", name).set("created_at", laravel::now()).set("updated_at", laravel::now())).await?;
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
