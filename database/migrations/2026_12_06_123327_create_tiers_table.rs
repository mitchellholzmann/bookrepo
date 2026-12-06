use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tiers", |table| {
            table.id();
            table.foreign_id("writer_id").constrained().cascade_on_delete();
            table.string("name");
            table.text("description").nullable();
            table.integer("level");
            table.timestamps();

            table.index(["writer_id", "level"]);
        })
        .await
}
