use laravel::db::{self, Values, seeder};
use laravel::model::create;

use crate::models::User;

/// The panel's sign-in for local testing: admin@example.com / password.
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    let admin = create!(User::factory() {
        name: "Ada Admin",
        email: "admin@example.com",
    })
    .await?;

    alfakit::notifications::Notification::make()
        .title("Welcome to the panel")
        .body("Notifications sent with send_to_database() show up here.")
        .info()
        .actions([alfakit::notifications::NotificationAction::make("posts").label("Open posts").url("/admin/posts").mark_as_read()])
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
                    .set("created_at", laravel::now())
                    .set("updated_at", laravel::now()),
            )
            .await?;
    }

    Ok(())
}
