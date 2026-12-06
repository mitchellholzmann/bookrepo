use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("purchases", |table| {
            table.id();
            table.foreign_id("user_id").constrained().restrict_on_delete();
            table.foreign_id("story_id").constrained().restrict_on_delete();
            // Empty when the whole story was bought.
            table
                .foreign_id("chapter_id")
                .nullable()
                .constrained()
                .restrict_on_delete();
            table.string("stripe_checkout_session_id").unique();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .alter("payments", |table| {
            table
                .foreign_id("purchase_id")
                .nullable()
                .unique()
                .constrained()
                .restrict_on_delete();
        })
        .await
}
