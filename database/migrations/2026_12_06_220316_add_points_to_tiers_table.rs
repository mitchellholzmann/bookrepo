use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("tiers", |table| {
            // What a member gets with every month they pay for.
            table.integer("points").unsigned().default(0);
        })
        .await
}
