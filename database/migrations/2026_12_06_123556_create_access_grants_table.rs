use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("access_grants", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("tier_id").constrained().cascade_on_delete();
            table.timestamp("ends_at").nullable();
            table.timestamps();
        })
        .await
}
