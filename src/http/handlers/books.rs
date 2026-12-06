use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Book, Purchase, User};

/// The books a reader bought, to download again whenever they like.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let theirs = Purchase::user_id.eq(user.id) & Purchase::refunded_at.is_null();
    let books = Book::query()
        .has_where(Book::purchases, theirs)
        .with(Book::story)
        .order_by(Book::title)
        .get()
        .await?;
    let mut cards = Vec::new();

    for book in books {
        let writer = book.story.writer().first_or_fail().await?;

        cards.push(json!({
            "id": book.id,
            "title": book.title,
            "cover_url": book.cover_url_with(&book.story).await?,
            "story": json!({ "title": book.story.title, "slug": book.story.slug }),
            "writer": writer.pen_name,
        }));
    }

    head::merge(Head::new().title("Your books"));

    Ok(inertia::render("books/Index", props! { books => cards }))
}
