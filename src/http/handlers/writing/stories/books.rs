use laravel::config::Section;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::config::payments::Payments;
use crate::models::{Book, Chapter, Story, StoryPolicy, User};
use crate::support::{epub, money};

pub mod cover;
pub mod file;

#[laravel::input]
#[validate(authorize(StoryPolicy::update, route("story")))]
pub struct WriteBook {
    #[validate(required, max_length(255))]
    title: String,
    #[validate(required)]
    price: String,
    /// Empty for the first chapter the story has.
    first_chapter: Option<u64>,
    /// Empty for the last chapter the story has.
    last_chapter: Option<u64>,
    #[serde(default)]
    on_sale: bool,
    #[validate(required, max_length(35))]
    language: String,
}

impl WriteBook {
    fn price(&self) -> laravel::Result<u32> {
        let Some(price) = money::price(&self.price) else {
            invalid!(price => "Give a price between 1.00 and 9,999.99, such as 5 or 7.50.");
        };

        Ok(price)
    }

    fn language(&self) -> laravel::Result<&str> {
        if !epub::is_language(&self.language) {
            invalid!(language => "Give the code of a language, such as en, nl or pt-BR.");
        }

        Ok(&self.language)
    }

    /// A book begins and ends at chapters of its story, and does not end before it begins.
    async fn check_chapters(&self, story: &Story) -> laravel::Result<()> {
        let first = match self.first_chapter {
            Some(id) => story.chapters().filter(Chapter::id.eq(id)).first().await?,
            None => None,
        };
        let last = match self.last_chapter {
            Some(id) => story.chapters().filter(Chapter::id.eq(id)).first().await?,
            None => None,
        };

        if self.first_chapter.is_some() && first.is_none() {
            invalid!(first_chapter => "Pick one of the chapters of this story.");
        }
        if self.last_chapter.is_some() && last.is_none() {
            invalid!(last_chapter => "Pick one of the chapters of this story.");
        }
        if let (Some(first), Some(last)) = (first, last)
            && last.position < first.position
        {
            invalid!(last_chapter => "A book cannot end before the chapter it begins with.");
        }

        Ok(())
    }
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    payments: Section<Payments>,
    story: Story,
) -> laravel::Result<Page> {
    user.authorize(StoryPolicy::update, &story).await?;

    let mut books = Vec::new();

    for book in story
        .books()
        .with((Book::first_chapter, Book::last_chapter))
        .order_by(Book::id)
        .get()
        .await?
    {
        books.push(json!({
            "id": book.id,
            "title": book.title,
            "price": book.price,
            "on_sale": book.on_sale,
            "cover_url": book.cover_url().await?,
            "first_chapter": book.first_chapter.as_ref().map(|chapter| &chapter.title),
            "last_chapter": book.last_chapter.as_ref().map(|chapter| &chapter.title),
            "chapters": book.chapters().await?.count().await?,
            "chapters_out": book.chapters_out().await?.count().await?,
        }));
    }

    head::merge(Head::new().title(format!("Books · {}", story.title)));

    Ok(inertia::render(
        "writing/books/Index",
        props! {
            story => json!({ "id": story.id, "title": story.title }),
            books,
            currency => payments.currency(),
        },
    ))
}

pub async fn create(
    Authenticated(user): Authenticated<User>,
    payments: Section<Payments>,
    story: Story,
) -> laravel::Result<Page> {
    user.authorize(StoryPolicy::update, &story).await?;

    head::merge(Head::new().title("New book"));

    Ok(inertia::render(
        "writing/books/Create",
        props! {
            story => json!({ "id": story.id, "title": story.title }),
            chapters => chapters_of(&story).await?,
            currency => payments.currency(),
        },
    ))
}

pub async fn store(story: Story, Valid(form): Valid<WriteBook>) -> laravel::Result<Redirect> {
    let price = form.price()?;
    form.language()?;
    form.check_chapters(&story).await?;

    let book = create!(story.books() {
        title: form.title,
        price: price,
        first_chapter_id: form.first_chapter,
        last_chapter_id: form.last_chapter,
        on_sale: form.on_sale,
        language: form.language,
    })
    .await?;

    Ok(redirect!(edit, &story, &book).with("status", "The book is added. Give it a cover here."))
}

pub async fn edit(
    Authenticated(user): Authenticated<User>,
    payments: Section<Payments>,
    story: Story,
    book: Book,
) -> laravel::Result<Page> {
    user.authorize(StoryPolicy::update, &story).await?;

    head::merge(Head::new().title(&book.title));

    Ok(inertia::render(
        "writing/books/Edit",
        props! {
            story => json!({ "id": story.id, "title": story.title }),
            book => json!({
                "id": book.id,
                "title": book.title,
                "price": book.price,
                "first_chapter_id": book.first_chapter_id,
                "last_chapter_id": book.last_chapter_id,
                "on_sale": book.on_sale,
                "language": book.language,
                "cover_url": book.cover_url().await?,
                "own_file": book.own_file().await?.is_some(),
                "chapters_out": book.chapters_out().await?.count().await?,
            }),
            bought => book.is_bought().await?,
            chapters => chapters_of(&story).await?,
            currency => payments.currency(),
        },
    ))
}

pub async fn update(story: Story, mut book: Book, Valid(form): Valid<WriteBook>) -> laravel::Result<Redirect> {
    let price = form.price()?;
    form.language()?;
    form.check_chapters(&story).await?;

    update!(book {
        title: form.title,
        price: price,
        first_chapter_id: form.first_chapter,
        last_chapter_id: form.last_chapter,
        on_sale: form.on_sale,
        language: form.language,
    })
    .await?;

    Ok(redirect!(index, &story).with("status", "The book is saved."))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, story: Story, book: Book) -> laravel::Result<Redirect> {
    user.authorize(StoryPolicy::update, &story).await?;

    if book.is_bought().await? {
        invalid!(book => "This book cannot be deleted, because readers have bought it.");
    }

    book.delete().await?;

    Ok(redirect!(index, &story).with("status", "The book is deleted."))
}

/// The chapters a book of the story can begin and end with, in reading order.
async fn chapters_of(story: &Story) -> laravel::Result<Vec<Value>> {
    let chapters = story.chapters().order_by(Chapter::position).get().await?;

    Ok(chapters
        .iter()
        .map(|chapter| json!({ "id": chapter.id, "title": chapter.title, "state": chapter.publish_state() }))
        .collect())
}
