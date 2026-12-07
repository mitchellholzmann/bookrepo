use laravel::auth::Auth;
use laravel::config::Section;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};
use spatie_permission::HasRoles;

use crate::config::payments::Payments;
use crate::config::services::Stripe;
use crate::models::{Book, Chapter, Role, Story, StoryPolicy, User, Writer};

pub mod file;
pub mod purchase;

/// The books of a writer that readers can buy, as shown in a list on a public page.
/// None while the site takes no payments.
pub async fn cards_of(writer: &Writer, stripe: &Stripe, payments: &Payments) -> laravel::Result<Vec<Value>> {
    let books = Book::query()
        .has_where(Book::story, Story::writer_id.eq(writer.id))
        .with(Book::story)
        .order_by(Book::id);

    cards(books.get().await?, stripe, payments).await
}

/// The books of a story that readers can buy, as shown in a list on a public page.
pub async fn cards_for(story: &Story, stripe: &Stripe, payments: &Payments) -> laravel::Result<Vec<Value>> {
    let books = story.books().with(Book::story).order_by(Book::id);

    cards(books.get().await?, stripe, payments).await
}

async fn cards(books: Vec<Book>, stripe: &Stripe, payments: &Payments) -> laravel::Result<Vec<Value>> {
    let mut cards = Vec::new();
    let currency = payments.currency();

    if !stripe.is_set() {
        return Ok(cards);
    }

    for book in books {
        let chapters = book.chapters_out().await?.count().await?;

        if book.on_sale && chapters > 0 {
            cards.push(json!({
                "id": book.id,
                "title": book.title,
                "price": book.price,
                "currency": currency,
                "cover_url": book.cover_url_with(&book.story).await?,
                "story": json!({ "title": book.story.title, "slug": book.story.slug }),
                "chapters": chapters,
            }));
        }
    }

    Ok(cards)
}

/// The books a reader can buy that have this chapter, which is out, in them. Such a book opens the chapter.
pub async fn offers_with(story: &Story, chapter: &Chapter, stripe: &Stripe) -> laravel::Result<Vec<Value>> {
    let mut offers = Vec::new();

    if !stripe.is_set() {
        return Ok(offers);
    }

    for book in story
        .books()
        .filter(Book::on_sale.eq(true))
        .order_by(Book::id)
        .get()
        .await?
    {
        if book
            .chapters()
            .await?
            .filter(Chapter::id.eq(chapter.id))
            .exists()
            .await?
        {
            offers.push(json!({ "id": book.id, "title": book.title, "price": book.price }));
        }
    }

    Ok(offers)
}

/// Whether someone gets the file of a book: a reader who bought it, the writer of its story or an admin.
pub async fn gets_file(user: &User, story: &Story, book: &Book) -> laravel::Result<bool> {
    Ok(book.is_owned_by(user).await?
        || user.can(StoryPolicy::update, story).await?
        || user.has_role(Role::Admin).await?)
}

/// The page of a book. Readers see a book that can be bought, and one they have. Its writer also sees it before that.
pub async fn show(
    auth: Auth<User>,
    stripe: Section<Stripe>,
    payments: Section<Payments>,
    story: Story,
    book: Book,
) -> laravel::Result<Page> {
    let chapters = book.chapters_out().await?.get().await?;
    let for_sale = stripe.is_set() && book.on_sale && !chapters.is_empty();

    let user = auth.user().await?;
    let owned = match &user {
        Some(user) => book.is_owned_by(user).await?,
        None => false,
    };
    let download = match &user {
        Some(user) => gets_file(user, &story, &book).await?,
        None => false,
    };

    laravel::abort_unless(for_sale || download, 404)?;

    let writer = story.writer().first_or_fail().await?;

    head::merge(Head::new().title(&book.title));

    Ok(inertia::render(
        "stories/books/Show",
        props! {
            book => json!({
                "id": book.id,
                "title": book.title,
                "price": book.price,
                "cover_url": book.cover_url_with(&story).await?,
            }),
            story => json!({ "title": story.title, "slug": story.slug }),
            writer => json!({ "pen_name": writer.pen_name, "slug": writer.slug }),
            chapters => chapters.iter().map(chapter_line).collect::<Vec<_>>(),
            currency => payments.currency(),
            for_sale,
            owned,
            download,
        },
    ))
}

fn chapter_line(chapter: &Chapter) -> Value {
    json!({ "id": chapter.id, "title": chapter.title })
}
