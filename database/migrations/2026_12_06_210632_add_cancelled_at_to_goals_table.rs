use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("goals", |table| {
            // Set when the writer cancelled the goal. What readers gave for it goes back to them.
            table.timestamp("cancelled_at").nullable();
        })
        .await
}
