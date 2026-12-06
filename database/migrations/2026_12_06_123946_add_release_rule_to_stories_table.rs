use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("stories", |table| {
            table.string("release_mode").default("open");
            table.integer("public_wait").unsigned().default(0);
        })
        .await
}
