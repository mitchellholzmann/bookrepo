use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("tiers", |table| {
            // What a month costs, in cents. A tier without a price is only given by hand.
            table.integer("price").unsigned().nullable();
            table.string("currency").length(3).nullable();
        })
        .await
}
