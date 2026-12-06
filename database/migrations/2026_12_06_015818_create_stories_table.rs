use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("stories", |table| {
            table.id();
            table.foreign_id("writer_id").constrained().cascade_on_delete();
            table.string("title");
            table.string("slug").nullable().unique();
            table.text("synopsis").nullable();
            table.string("status").default("ongoing");
            table.timestamps();
        })
        .await
}
