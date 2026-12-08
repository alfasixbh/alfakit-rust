use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("articles", |table| {
            table.id();
            table.string("title").length(120);
            table.string("slug").unique();
            table.text("body").nullable();
            table.text("summary").nullable();
            table.string("status").default("draft");
            table.boolean("is_featured").default(false);
            table.integer("views").default(0);
            table.decimal("price", 8, 2).nullable();
            table.string("contact_email").nullable();
            table.string("website_url").nullable();
            table.date("published_on").nullable();
            table.timestamp("published_at").nullable();
            table.json("meta").nullable();
            table.foreign_id("user_id").nullable().constrained();
            table.timestamps();
            table.soft_deletes();
        })
        .await
}
