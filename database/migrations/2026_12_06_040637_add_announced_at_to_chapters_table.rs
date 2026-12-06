use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("chapters", |table| {
            table.timestamp("announced_at").nullable();
        })
        .await
}
