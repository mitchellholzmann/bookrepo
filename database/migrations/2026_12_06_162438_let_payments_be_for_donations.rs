use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("payments", |table| {
            // A payment is for a membership or for a donation, and a donation can come from a guest.
            table.foreign_id("user_id").nullable().change();
            table.foreign_id("membership_id").nullable().change();
            table.string("stripe_invoice_id").nullable().change();

            table
                .foreign_id("donation_id")
                .nullable()
                .unique()
                .constrained()
                .restrict_on_delete();
            // A payment that Stripe made no invoice for is known by this id.
            table.string("stripe_payment_intent_id").nullable().unique();
        })
        .await
}
