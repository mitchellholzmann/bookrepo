use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("books", |table| {
            // The language of the text as a code, such as en or nl. An e-reader picks
            // its dictionary and the way it breaks words by it.
            table.string("language").length(35).default("en");
        })
        .await
}
