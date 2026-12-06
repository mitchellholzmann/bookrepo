use laravel::auth::policy;
use laravel::db::{self, Builder, col};
use laravel::model::{
    BelongsTo, BelongsToMany, Changes, Draft, Faker, HasMany, Hooks, IntoCreate, create, factory, model, update,
};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use spatie_medialibrary::{Collection, Conversion, Fit, MediaLibrary, ModelRef};
use spatie_sluggable::SlugOptions;

use crate::models::{Chapter, ChapterLine, User, Writer};

#[model(hooks)]
pub struct Story {
    pub id: u64,
    pub writer_id: u64,
    pub title: String,
    pub slug: Option<String>,
    pub synopsis: Option<String>,
    #[default]
    pub status: StoryStatus,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub writer: BelongsTo<Writer>,
    #[has_many]
    pub chapters: HasMany<Chapter>,
    #[belongs_to_many(table = "follows")]
    pub followers: BelongsToMany<User>,
}

impl Story {
    pub const COVERS: &str = "cover";
    const PORTRAIT_COVER: &str = "portrait";

    // The slug is part of the address of the story's page, so it stays the
    // same when the title changes.
    fn slug_options() -> SlugOptions<Self> {
        SlugOptions::create(Self::slug)
            .generate_slugs_from(Self::title)
            .do_not_generate_slugs_on_update()
    }

    pub async fn next_chapter_position(&self) -> laravel::Result<i32> {
        let last = self.chapters().max(Chapter::position).await?;

        Ok(last.unwrap_or(0) + 1)
    }

    /// The chapters readers can open, in reading order.
    pub async fn chapters_out(&self) -> laravel::Result<Vec<ChapterLine>> {
        db::table("chapters")
            .select(["id", "title", "published_at"])
            .filter(col("story_id").eq(self.id) & col("published_at").le(laravel::now().timestamp()))
            .order_by("position")
            .get()
            .await
    }

    /// Stories with at least one chapter that readers can open.
    pub fn is_public(stories: Builder<Self>) -> Builder<Self> {
        stories.has_where(Self::chapters, Chapter::is_out())
    }

    pub async fn arrange_chapters(&self, ids: &[u64]) -> laravel::Result<()> {
        db::transaction(async |_| {
            for (position, id) in (1..).zip(ids) {
                update!(self.chapters().filter(Chapter::id.eq(*id)) { position: position }).await?;
            }

            Ok(())
        })
        .await
    }

    pub fn covers() -> Collection {
        Collection::new(Self::COVERS)
            .single_file()
            .accepts_mime_types(["image/jpeg", "image/png"])
            .conversion(
                Conversion::new(Self::PORTRAIT_COVER)
                    .fit(Fit::Crop, 600, 900)
                    .non_queued()
                    .non_optimized(),
            )
    }

    pub fn media_owner(&self) -> laravel::Result<ModelRef> {
        Ok(ModelRef::from_model(self)?)
    }

    pub async fn cover_url(&self) -> laravel::Result<Option<String>> {
        let library = laravel::resolve::<MediaLibrary>().await?;
        let url = library
            .get_first_media_url(&self.media_owner()?, Self::COVERS, Self::PORTRAIT_COVER)
            .await?;

        Ok(Some(url).filter(|url| !url.is_empty()))
    }
}

impl Hooks for Story {
    async fn creating(story: &mut Draft<Self>) -> laravel::Result<()> {
        Self::slug_options().on_create(story).await
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        Self::slug_options().on_update(self, changes).await
    }

    async fn deleting(&self) -> laravel::Result<()> {
        let library = laravel::resolve::<MediaLibrary>().await?;

        Ok(library.delete_owner(&self.media_owner()?, false).await?)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum StoryStatus {
    #[default]
    Ongoing,
    Completed,
    Hiatus,
}

pub struct StoryPolicy;

#[policy]
impl StoryPolicy {
    pub async fn update(user: &User, story: &Story) -> laravel::Result<bool> {
        Self::is_written_by(user, story).await
    }

    pub async fn delete(user: &User, story: &Story) -> laravel::Result<bool> {
        Self::is_written_by(user, story).await
    }
}

impl StoryPolicy {
    async fn is_written_by(user: &User, story: &Story) -> laravel::Result<bool> {
        user.writer().filter(Writer::id.eq(story.writer_id)).exists().await
    }
}

#[factory(Story)]
pub struct StoryFactory;

impl StoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Story> {
        create!(Story {
            writer: Writer::factory(),
            title: fake.sentence(),
            synopsis: fake.paragraph(),
        })
    }
}
