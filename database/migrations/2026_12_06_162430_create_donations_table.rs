use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("donations", |table| {
            table.id();
            table.foreign_id("writer_id").constrained().restrict_on_delete();
            // Empty for a donation by someone who was not logged in.
            table.foreign_id("user_id").nullable().constrained().restrict_on_delete();
            table.string("name").nullable();
            table.string("email");
            table.text("message").nullable();
            table.string("stripe_checkout_session_id").unique();
            table.timestamps();
        })
        .await
}
