use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("purchases", |table| {
            // Set when a book was bought. The story is then the one the book is of.
            table
                .foreign_id("book_id")
                .nullable()
                .constrained()
                .restrict_on_delete();
        })
        .await
}
