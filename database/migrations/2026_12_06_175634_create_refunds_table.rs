use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("refunds", |table| {
            table.id();
            table.foreign_id("payment_id").constrained().restrict_on_delete();
            table.integer("amount").unsigned();
            table.string("currency").length(3);
            table.string("stripe_refund_id").unique();
            table.timestamp("refunded_at");
            table.timestamps();
        })
        .await
}
