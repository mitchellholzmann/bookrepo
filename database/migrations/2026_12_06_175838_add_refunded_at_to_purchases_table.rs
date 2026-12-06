use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("purchases", |table| {
            // Set when the money went back. The buyer then no longer has what they bought.
            table.timestamp("refunded_at").nullable();
        })
        .await
}
