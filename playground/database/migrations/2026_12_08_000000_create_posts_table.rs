use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("posts", |table| {
            table.id();
            table.string("title");
            table.text("body").nullable();
            table.string("status");
            table.boolean("is_featured").default(false);
            table.timestamps();
        })
        .await
}
