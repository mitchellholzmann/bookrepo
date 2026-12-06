use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("contributions", |table| {
            // How many points a contribution was made with. It is made with money when this is zero.
            table.integer("points").unsigned().default(0);
            // A contribution with points has no checkout at Stripe.
            table.string("stripe_checkout_session_id").nullable().change();
        })
        .await?;

    tx.schema()
        .alter("point_entries", |table| {
            // The goal that points went into, or came back from when it was cancelled.
            // A cancelled goal can be deleted later, and the entry then stays without it.
            table.foreign_id("goal_id").nullable().constrained().null_on_delete();
        })
        .await
}
