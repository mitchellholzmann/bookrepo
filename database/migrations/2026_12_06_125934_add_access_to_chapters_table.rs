use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("chapters", |table| {
            table.boolean("always_open").default(false);
            // A tier that chapters are kept for cannot be deleted, or they would open to everyone.
            table
                .foreign_id("minimum_tier_id")
                .nullable()
                .references("tiers")
                .restrict_on_delete();
        })
        .await
}
