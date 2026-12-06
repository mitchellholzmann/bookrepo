use laravel::prelude::*;

use crate::http::handlers::stories::books;
use crate::models::{Book, Story, User};

/// The file of a book, for whoever has the book. It is made or read at this moment, so a reader
/// always gets the book as it is now.
pub async fn show(Authenticated(user): Authenticated<User>, story: Story, book: Book) -> laravel::Result<Response> {
    laravel::abort_unless(books::gets_file(&user, &story, &book).await?, 403)?;

    book.download().await
}
