use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("stories", |table| {
            // What a reader pays once to read for good, in cents. Without a price it is not sold.
            table.integer("chapter_price").unsigned().nullable();
            table.integer("story_price").unsigned().nullable();
        })
        .await
}
