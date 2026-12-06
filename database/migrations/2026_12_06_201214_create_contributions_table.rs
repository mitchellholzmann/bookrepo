use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("contributions", |table| {
            table.id();
            table.foreign_id("story_id").constrained().restrict_on_delete();
            // Empty for a contribution by someone who was not logged in.
            table.foreign_id("user_id").nullable().constrained().restrict_on_delete();
            // Empty for someone who does not want to be named.
            table.string("name").nullable();
            table.string("email");
            table.string("currency").length(3);
            // The part that counts for no goal yet, in cents.
            table.integer("waiting").unsigned();
            table.string("stripe_checkout_session_id").unique();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("contribution_shares", |table| {
            table.id();
            table.foreign_id("contribution_id").constrained().cascade_on_delete();
            table.foreign_id("goal_id").constrained().restrict_on_delete();
            // In cents.
            table.integer("amount").unsigned();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .alter("payments", |table| {
            table
                .foreign_id("contribution_id")
                .nullable()
                .unique()
                .constrained()
                .restrict_on_delete();
        })
        .await
}
