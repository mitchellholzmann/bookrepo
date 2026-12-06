use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("posts", |table| {
            table.id();
            table.foreign_id("writer_id").constrained().cascade_on_delete();
            table.string("title");
            table.string("slug").nullable().unique();
            table.long_text("body");
            table.timestamp("published_at").nullable();
            table.timestamps();
        })
        .await
}
