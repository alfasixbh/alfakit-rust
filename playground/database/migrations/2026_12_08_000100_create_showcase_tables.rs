use laravel::db::AnyTransaction;

/// Categories (for a relationship select) and showcase items: one column per form field type.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("categories", |table| {
            table.id();
            table.string("name");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("showcase_items", |table| {
            table.id();
            table.string("title");
            table.string("slug").nullable();
            table.string("email").nullable();
            table.double("quantity").nullable();
            table.text("summary").nullable();
            table.integer("category_id").nullable();
            table.string("status").nullable();
            table.text("tags").nullable();
            table.boolean("is_active").default(false);
            table.boolean("accepted").default(false);
            table.string("kind").nullable();
            table.string("priority").nullable();
            table.date("published_on").nullable();
            table.date_time("published_at").nullable();
            table.time("starts_at").nullable();
            table.string("color").nullable();
            table.string("code").nullable();
            table.text("snippet").nullable();
            table.string("amount").nullable();
            table.integer("amount_cents").nullable();
            table.double("rating").nullable();
            table.text("keywords").nullable();
            table.text("meta").nullable();
            table.string("icon").nullable();
            table.string("token").nullable();
            table.text("translations").nullable();
            table.text("items").nullable();
            table.text("blocks").nullable();
            table.text("attachments").nullable();
            table.string("cover").nullable();
            table.text("body_html").nullable();
            table.text("body_markdown").nullable();
            table.timestamps();
        })
        .await
}
