use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("memberships", |table| {
            // The lower tier a reader goes to when the month they paid for is over.
            table
                .foreign_id("next_tier_id")
                .nullable()
                .references("tiers")
                .restrict_on_delete();
        })
        .await
}
