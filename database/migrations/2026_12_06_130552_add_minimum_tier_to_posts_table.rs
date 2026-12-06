use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("posts", |table| {
            // A tier that posts are kept for cannot be deleted, or they would open to everyone.
            table
                .foreign_id("minimum_tier_id")
                .nullable()
                .references("tiers")
                .restrict_on_delete();
        })
        .await
}
