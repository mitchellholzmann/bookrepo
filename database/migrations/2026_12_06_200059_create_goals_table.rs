use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("goals", |table| {
            table.id();
            table.foreign_id("story_id").constrained().cascade_on_delete();
            table.integer("position");
            table.string("title");
            table.text("description").nullable();
            // Both in cents.
            table.integer("target").unsigned();
            table.integer("minimum").unsigned();
            table.string("currency").length(3);
            table.timestamps();

            table.index(["story_id", "position"]);
        })
        .await
}
