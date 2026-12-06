use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("books", |table| {
            table.id();
            table.foreign_id("story_id").constrained().cascade_on_delete();
            table.string("title");
            // In cents.
            table.integer("price").unsigned();
            // The first and the last chapter of the story that are in the book. Empty for
            // the first or the last chapter the story has. A chapter that marks where a
            // book begins or ends cannot be deleted, or the book would cover other chapters.
            table
                .foreign_id("first_chapter_id")
                .nullable()
                .references("chapters")
                .restrict_on_delete();
            table
                .foreign_id("last_chapter_id")
                .nullable()
                .references("chapters")
                .restrict_on_delete();
            table.boolean("on_sale").default(false);
            table.timestamps();
        })
        .await
}
