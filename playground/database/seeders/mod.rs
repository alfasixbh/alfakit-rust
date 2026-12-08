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

    // Comments (has-many) and tags (belongs-to-many) for the posts' relation managers.
    for (post, body) in [(1_i64, "First!"), (1, "Thanks for writing this."), (2, "Looking forward to the review.")] {
        db::table("comments")
            .insert(Values::new().set("post_id", post).set("body", body).set("created_at", laravel::now()).set("updated_at", laravel::now()))
            .await?;
    }

    for name in ["php", "rust", "laravel"] {
        db::table("tags").insert(Values::new().set("name", name).set("created_at", laravel::now()).set("updated_at", laravel::now())).await?;
    }

    db::table("post_tag").insert(Values::new().set("post_id", 1_i64).set("tag_id", 2_i64).set("note", "main")).await?;

    Ok(())
}
