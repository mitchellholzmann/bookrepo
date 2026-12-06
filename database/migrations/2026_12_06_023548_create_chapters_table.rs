use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("chapters", |table| {
            table.id();
            table.foreign_id("story_id").constrained().cascade_on_delete();
            table.integer("position");
            table.string("title");
            table.long_text("body");
            table.timestamps();

            table.index(["story_id", "position"]);
        })
        .await
}
