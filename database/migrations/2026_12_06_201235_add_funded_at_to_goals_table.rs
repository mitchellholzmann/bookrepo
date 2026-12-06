use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("goals", |table| {
            // Set when readers brought the whole amount together.
            table.timestamp("funded_at").nullable();
        })
        .await
}
