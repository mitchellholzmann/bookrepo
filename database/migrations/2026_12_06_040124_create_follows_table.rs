use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("follows", |table| {
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("story_id").constrained().cascade_on_delete();
            table.timestamp("created_at").use_current();

            table.unique(["user_id", "story_id"]);
        })
        .await
}
