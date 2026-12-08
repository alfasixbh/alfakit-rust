use laravel::db::AnyTransaction;

/// Comments of a post (has-many) and tags linked to posts (belongs-to-many, with a note).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("comments", |table| {
            table.id();
            table.foreign_id("post_id").index();
            table.text("body");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("tags", |table| {
            table.id();
            table.string("name");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("post_tag", |table| {
            table.foreign_id("post_id");
            table.foreign_id("tag_id");
            table.string("note").nullable();
            table.primary(["post_id", "tag_id"]);
        })
        .await
}
