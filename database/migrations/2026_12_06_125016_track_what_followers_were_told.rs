use laravel::db::AnyTransaction;

// A chapter can open to one follower before it opens to another, so one
// moment per chapter no longer says who was told about it. Each follow
// keeps the moment up to which its reader was told instead.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("follows", |table| {
            table.timestamp("notified_at").use_current();
        })
        .await?;

    tx.schema()
        .alter("chapters", |table| {
            table.drop_column("announced_at");
        })
        .await
}
