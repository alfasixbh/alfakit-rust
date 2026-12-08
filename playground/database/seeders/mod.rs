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

    // Authors of the posts (users 2 and 3), for the table's relationship column and filter.
    for (name, email) in [("Bob Writer", "bob@example.com"), ("Cy Editor", "cy@example.com")] {
        create!(User::factory() { name: name, email: email }).await?;
    }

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

    Ok(())
}
