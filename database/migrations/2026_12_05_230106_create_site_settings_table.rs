use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("site_settings", |table| {
            table.id();
            table
                .foreign_id("primary_writer_id")
                .nullable()
                .references("writers")
                .null_on_delete();
            table.timestamps();
        })
        .await
}
