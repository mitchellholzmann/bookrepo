use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("goals", |table| {
            // The chapter that came from the goal. A goal whose chapter is deleted waits for a chapter again.
            table
                .foreign_id("chapter_id")
                .nullable()
                .unique()
                .constrained()
                .null_on_delete();
        })
        .await
}
