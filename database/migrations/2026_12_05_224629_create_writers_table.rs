use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("writers", |table| {
            table.id();
            table.foreign_id("user_id").unique().constrained().cascade_on_delete();
            table.string("pen_name");
            table.string("slug").nullable().unique();
            table.text("bio").nullable();
            table.timestamps();
        })
        .await
}
