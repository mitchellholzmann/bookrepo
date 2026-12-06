use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("payments", |table| {
            table.id();
            table.foreign_id("user_id").constrained().restrict_on_delete();
            table.foreign_id("writer_id").constrained().restrict_on_delete();
            table.foreign_id("membership_id").constrained().restrict_on_delete();
            table.integer("amount").unsigned();
            table.string("currency").length(3);
            table.string("stripe_invoice_id").unique();
            // The number Stripe prints on the invoice and the receipt.
            table.string("number").nullable();
            table.timestamp("paid_at");
            table.timestamps();

            table.index(["user_id", "paid_at"]);
        })
        .await
}
