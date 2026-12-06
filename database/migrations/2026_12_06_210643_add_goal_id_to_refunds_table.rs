use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("refunds", |table| {
            // The goal that was cancelled, when that is why the money went back.
            table.foreign_id("goal_id").nullable().constrained().null_on_delete();
        })
        .await
}
