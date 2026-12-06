use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("point_entries", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("writer_id").constrained().cascade_on_delete();
            table.string("kind");
            // Above zero for points that came in, below zero for points that went.
            table.integer("amount");
            // What is left to use of points that came in, until they run out.
            table.integer("remaining").unsigned().default(0);
            table.timestamp("expires_at").nullable();
            // The paid month the points came with, or the refunded one they were taken back for.
            table.foreign_id("payment_id").nullable().constrained().restrict_on_delete();
            table.timestamps();

            table.unique(["payment_id", "kind"]);
            table.index(["user_id", "writer_id"]);
        })
        .await
}
