use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tier_waits", |table| {
            table.foreign_id("story_id").constrained().cascade_on_delete();
            table.foreign_id("tier_id").constrained().cascade_on_delete();
            table.integer("wait").unsigned();

            table.unique(["story_id", "tier_id"]);
        })
        .await
}
