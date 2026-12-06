use laravel::db::Builder;
use laravel::model::{BelongsTo, Faker, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use spatie_medialibrary::{Collection, MediaLibrary, ModelRef};

use crate::models::{Chapter, Story};

/// An edition of a story, or of a part of it, that a writer sells as a file to keep.
#[model(hooks)]
pub struct Book {
    pub id: u64,
    pub story_id: u64,
    pub title: String,
    /// What a reader pays once for the book, in cents.
    pub price: u32,
    /// The first chapter of the story that is in the book. Empty for the first chapter the story has.
    pub first_chapter_id: Option<u64>,
    /// The last chapter that is in the book. Empty for the last chapter the story has.
    pub last_chapter_id: Option<u64>,
    /// Readers can only buy a book that is on sale.
    #[default]
    pub on_sale: bool,
    /// The language of the text as a code, such as `en` or `nl`.
    #[default]
    pub language: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub story: BelongsTo<Story>,
    #[belongs_to]
    pub first_chapter: BelongsTo<Option<Chapter>>,
    #[belongs_to]
    pub last_chapter: BelongsTo<Option<Chapter>>,
}

impl Book {
    /// The chapters of the story that are in the book, in reading order.
    pub async fn chapters(&self) -> laravel::Result<Builder<Chapter>> {
        let mut chapters = Chapter::query().filter(Chapter::story_id.eq(self.story_id));

        if let Some(first) = self.first_chapter().first().await? {
            chapters = chapters.filter(Chapter::position.ge(first.position));
        }
        if let Some(last) = self.last_chapter().first().await? {
            chapters = chapters.filter(Chapter::position.le(last.position));
        }

        Ok(chapters.order_by(Chapter::position))
    }

    /// A book has a cover of its own, in the shape of the cover of a story.
    pub fn covers() -> Collection {
        Story::covers()
    }

    pub fn media_owner(&self) -> laravel::Result<ModelRef> {
        Ok(ModelRef::from_model(self)?)
    }

    pub async fn cover_url(&self) -> laravel::Result<Option<String>> {
        Story::cover_url_of(&self.media_owner()?).await
    }
}

impl Chapter {
    /// Whether a book begins or ends with this chapter.
    pub async fn marks_a_book(&self) -> laravel::Result<bool> {
        Book::query()
            .filter(Book::first_chapter_id.eq(self.id) | Book::last_chapter_id.eq(self.id))
            .exists()
            .await
    }
}

impl Hooks for Book {
    async fn deleting(&self) -> laravel::Result<()> {
        let library = laravel::resolve::<MediaLibrary>().await?;

        Ok(library.delete_owner(&self.media_owner()?, false).await?)
    }
}

#[factory(Book)]
pub struct BookFactory;

impl BookFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Book> {
        create!(Book {
            story: Story::factory(),
            title: fake.sentence(),
            price: 500_u32,
        })
    }
}
