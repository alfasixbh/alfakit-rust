use laravel::db::AnyTransaction;

/// Laravel's `notifications` table, for the panel's bell.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    alfakit::notifications::database::create_table(tx).await
}
