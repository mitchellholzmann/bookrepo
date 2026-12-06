use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("memberships", |table| {
            table.id();
            table.foreign_id("user_id").constrained().restrict_on_delete();
            table.foreign_id("tier_id").constrained().restrict_on_delete();
            table.string("stripe_subscription_id").unique();
            table.string("status");
            table.integer("price").unsigned();
            table.string("currency").length(3);
            table.timestamp("renews_at").nullable();
            table.boolean("cancel_at_period_end").default(false);
            table.timestamp("ended_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .alter("users", |table| {
            table.string("stripe_customer_id").nullable().unique();
        })
        .await?;

    tx.schema()
        .alter("tiers", |table| {
            table.string("stripe_product_id").nullable();
        })
        .await?;

    tx.schema()
        .alter("access_grants", |table| {
            // The tier a membership gives. Tiers given by hand have no membership.
            table
                .foreign_id("membership_id")
                .nullable()
                .unique()
                .constrained()
                .cascade_on_delete();
        })
        .await
}
