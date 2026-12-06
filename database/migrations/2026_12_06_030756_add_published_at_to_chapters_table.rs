use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("chapters", |table| {
            table.timestamp("published_at").nullable();
        })
        .await
}
