use laravel::db::Builder;
use laravel::http::Download;
use laravel::model::{BelongsTo, Faker, HasMany, Hooks, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use spatie_medialibrary::{Collection, Media, MediaLibrary, ModelRef};

use crate::http::handlers::stories;
use crate::models::{Chapter, Purchase, Story};
use crate::support::epub::{Epub, Section};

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
    #[has_many]
    pub purchases: HasMany<Purchase>,
}

impl Book {
    pub const FILES: &str = "file";
    const EPUB: &str = "application/epub+zip";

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

    /// The chapters in the book that readers can open, in reading order.
    pub async fn chapters_out(&self) -> laravel::Result<Builder<Chapter>> {
        Ok(self.chapters().await?.filter(Chapter::is_out()))
    }

    /// Whether the book can be sold once the site takes payments: it is on sale and has a chapter that is out.
    pub async fn is_ready_to_sell(&self) -> laravel::Result<bool> {
        Ok(self.on_sale && self.chapters_out().await?.exists().await?)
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

    /// The cover readers see: the one of the book, or else the one of its story.
    pub async fn cover_url_with(&self, story: &Story) -> laravel::Result<Option<String>> {
        match self.cover_url().await? {
            Some(cover) => Ok(Some(cover)),
            None => story.cover_url().await,
        }
    }

    /// A file of the book that the writer made themselves. It is kept where only the site reaches it.
    pub fn files() -> Collection {
        // The library sees an EPUB as the zip archive it is. The form checks that it is a book.
        Collection::new(Self::FILES)
            .single_file()
            .use_disk("local")
            .accepts_mime_types(["application/zip", Self::EPUB])
    }

    pub async fn own_file(&self) -> laravel::Result<Option<Media>> {
        let library = laravel::resolve::<MediaLibrary>().await?;

        Ok(library.get_first_media(&self.media_owner()?, Self::FILES).await?)
    }

    /// The book as a download: the file of the writer, or else one made from the chapters as they are now.
    pub async fn download(&self) -> laravel::Result<Response> {
        let name = match self.title.slug() {
            slug if slug.is_empty() => "book.epub".to_string(),
            slug => format!("{slug}.epub"),
        };
        let Some(file) = self.own_file().await? else {
            return Ok(Download::new(name, self.epub().await?).into_response());
        };
        let library = laravel::resolve::<MediaLibrary>().await?;

        Ok(library
            .response(&file, "", false)?
            .name(name)
            .content_type(Self::EPUB)
            .into_response())
    }

    /// The chapters in the book that are out, as an EPUB file.
    pub async fn epub(&self) -> laravel::Result<Vec<u8>> {
        let story = self.story().first_or_fail().await?;
        let writer = story.writer().first_or_fail().await?;
        let chapters = self.chapters_out().await?.get().await?;
        let cover = match Story::cover_image_of(&self.media_owner()?).await? {
            Some(cover) => Some(cover),
            None => Story::cover_image_of(&story.media_owner()?).await?,
        };
        let changed = chapters.iter().map(|chapter| chapter.updated_at).max();

        Epub {
            identifier: &route!(stories::books::show, &story, self)?,
            title: &self.title,
            author: &writer.pen_name,
            language: &self.language,
            modified: changed.map_or(self.updated_at, |changed| changed.max(self.updated_at)),
            cover: cover.as_deref(),
            chapters: chapters
                .iter()
                .map(|chapter| Section {
                    title: &chapter.title,
                    body: &chapter.body,
                })
                .collect(),
        }
        .write()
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
