use laravel::db::AnyTransaction;

/// Posts get an author (a user) and soft deletes, for the table's relationship column, filters
/// and the trashed filter.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("posts", |table| {
            table.big_integer("author_id").nullable().index();
            table.timestamp("deleted_at").nullable();
        })
        .await
}
