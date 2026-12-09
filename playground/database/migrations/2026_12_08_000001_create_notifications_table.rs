use laravel::db::Transaction;

/// Laravel's `notifications` table, for the panel's bell.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    alfakit::notifications::database::create_table(tx).await
}
