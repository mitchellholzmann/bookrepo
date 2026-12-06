use laravel::auth::policy;
use laravel::db::{self, Builder, col};
use laravel::model::{
    BelongsTo, BelongsToMany, Changes, Draft, Faker, HasMany, Hooks, IntoCreate, create, factory, model, update,
};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use spatie_medialibrary::{Collection, Conversion, Fit, MediaLibrary, ModelRef};
use spatie_permission::HasRoles;
use spatie_sluggable::SlugOptions;

use crate::models::{
    Audience, Book, Chapter, ChapterLine, Goal, ListedChapter, Lock, Purchase, ReleaseMode, Role, TierWait, User,
    Writer,
};

#[model(hooks)]
pub struct Story {
    pub id: u64,
    pub writer_id: u64,
    pub title: String,
    pub slug: Option<String>,
    pub synopsis: Option<String>,
    #[default]
    pub status: StoryStatus,
    #[default]
    pub release_mode: ReleaseMode,
    /// How far readers without a tier stay behind the newest chapter, in days or chapters.
    #[default]
    pub public_wait: u32,
    /// What a reader pays once to read one closed chapter for good, in cents. Empty when chapters are not sold.
    pub chapter_price: Option<u32>,
    /// What a reader pays once to read every chapter as soon as it is out, in cents. Empty when the story is not sold.
    pub story_price: Option<u32>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub writer: BelongsTo<Writer>,
    #[has_many]
    pub chapters: HasMany<Chapter>,
    #[has_many]
    pub goals: HasMany<Goal>,
    #[has_many]
    pub books: HasMany<Book>,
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
            .left_join("tiers", col("tiers.id").eq(col("chapters.minimum_tier_id")))
            .select([
                "chapters.id",
                "chapters.title",
                "chapters.published_at",
                "chapters.always_open",
                "tiers.level as minimum_level",
                "tiers.name as minimum_tier",
            ])
            .filter(col("chapters.story_id").eq(self.id))
            .filter(col("chapters.published_at").le(laravel::now().timestamp()))
            .order_by("chapters.position")
            .get()
            .await
    }

    /// The chapters that are out, in reading order, with what keeps this reader from opening each.
    pub async fn chapters_for(&self, reader: Option<&User>) -> laravel::Result<Vec<ListedChapter>> {
        let chapters = self.chapters_out().await?;
        let locks = self.locks_for(reader, &chapters).await?;

        Ok(chapters
            .into_iter()
            .zip(locks)
            .map(|(line, lock)| ListedChapter { line, lock })
            .collect())
    }

    /// What keeps a reader from opening each of the chapters that are out, given in reading order.
    /// A chapter the reader bought is open to them, and so is every chapter of a story they bought.
    /// A chapter that is kept for a tier is never sold by itself or with the story, so it stays
    /// with that tier, unless the reader has a book with the chapter in it.
    pub async fn locks_for(
        &self,
        reader: Option<&User>,
        chapters: &[ChapterLine],
    ) -> laravel::Result<Vec<Option<Lock>>> {
        let audience = self.audience_of(reader).await?;
        let mut locks = self.release_mode.locks(audience, chapters);

        let Some(reader) = reader.filter(|_| locks.iter().any(Option::is_some)) else {
            return Ok(locks);
        };
        let bought = Purchase::of(reader, self).await?;

        for (chapter, lock) in chapters.iter().zip(&mut locks) {
            let paid_for = lock.as_ref().is_some_and(Lock::is_for_sale) && bought.covers(chapter.id);

            if paid_for || bought.has_in_a_book(chapter.id) {
                *lock = None;
            }
        }

        Ok(locks)
    }

    /// What a reader pays once for a closed chapter, when chapters are sold.
    /// A story that is open to everyone has nothing to sell.
    pub fn price_of_chapter(&self) -> Option<u32> {
        self.chapter_price.filter(|_| self.release_mode != ReleaseMode::Open)
    }

    /// What a reader pays once for the whole story, when it is sold.
    pub fn price_of_story(&self) -> Option<u32> {
        self.story_price.filter(|_| self.release_mode != ReleaseMode::Open)
    }

    /// Readers without a tier.
    pub fn everyone(&self) -> Audience {
        Audience::Readers {
            wait: self.public_wait,
            level: 0,
        }
    }

    /// The audience a reader belongs to: by their tier with the writer, if they have one.
    pub async fn audience_of(&self, reader: Option<&User>) -> laravel::Result<Audience> {
        let Some(reader) = reader else {
            return Ok(self.everyone());
        };

        if reader.can(StoryPolicy::update, self).await? || reader.has_role(Role::Admin).await? {
            return Ok(Audience::Everything);
        }

        let Some(tier) = reader.tier_with(self.writer_id).await? else {
            return Ok(self.everyone());
        };
        let tiers = self.tier_waits().await?;

        Ok(tiers
            .iter()
            .find(|wait| wait.id == tier.id)
            .map_or(self.everyone(), TierWait::audience))
    }

    /// How far each tier of the writer stays behind the newest chapter, from
    /// the lowest tier to the highest. A tier never waits longer than the
    /// tiers below it, or than readers without a tier.
    pub async fn tier_waits(&self) -> laravel::Result<Vec<TierWait>> {
        let mut waits: Vec<TierWait> = db::table("tiers")
            .left_join(
                "tier_waits",
                col("tier_waits.tier_id").eq(col("tiers.id")) & col("tier_waits.story_id").eq(self.id),
            )
            .select(["tiers.id", "tiers.name", "tiers.level", "tier_waits.wait"])
            .filter(col("tiers.writer_id").eq(self.writer_id))
            .order_by("tiers.level")
            .get()
            .await?;

        let mut longest = self.public_wait;

        for tier in &mut waits {
            longest = tier.wait.map_or(longest, |wait| wait.min(longest));
            tier.wait = Some(longest);
        }

        Ok(waits)
    }

    pub async fn set_tier_waits(&self, waits: &[(u64, u32)]) -> laravel::Result<()> {
        db::transaction(async |_| {
            db::table("tier_waits")
                .filter(col("story_id").eq(self.id))
                .delete()
                .await?;

            for (tier, wait) in waits {
                db::table("tier_waits")
                    .insert(db::values! { story_id: self.id, tier_id: *tier, wait: *wait })
                    .await?;
            }

            Ok(())
        })
        .await
    }

    /// Stories with at least one chapter that readers can open.
    pub fn is_public(stories: Builder<Self>) -> Builder<Self> {
        stories.has_where(Self::chapters, Chapter::is_out())
    }

    pub async fn next_goal_position(&self) -> laravel::Result<i32> {
        let last = self.goals().max(Goal::position).await?;

        Ok(last.unwrap_or(0) + 1)
    }

    pub async fn arrange_goals(&self, ids: &[u64]) -> laravel::Result<()> {
        db::transaction(async |_| {
            for (position, id) in (1..).zip(ids) {
                update!(self.goals().filter(Goal::id.eq(*id)) { position: position }).await?;
            }

            Ok(())
        })
        .await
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
        Self::cover_url_of(&self.media_owner()?).await
    }

    /// The upright cover of a story, or of a book of one, as a JPEG image.
    pub(super) async fn cover_image_of(owner: &ModelRef) -> laravel::Result<Option<Vec<u8>>> {
        let library = laravel::resolve::<MediaLibrary>().await?;

        match library.get_first_media(owner, Self::COVERS).await? {
            Some(cover) => Ok(Some(library.download(&cover, Self::PORTRAIT_COVER).await?.bytes)),
            None => Ok(None),
        }
    }

    /// The address of the upright cover of a story, or of a book of one.
    pub(super) async fn cover_url_of(owner: &ModelRef) -> laravel::Result<Option<String>> {
        let library = laravel::resolve::<MediaLibrary>().await?;
        let url = library
            .get_first_media_url(owner, Self::COVERS, Self::PORTRAIT_COVER)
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
        // The database would remove the books by itself, but without
        // running their hooks, which would leave their covers behind.
        for book in self.books().get().await? {
            book.delete().await?;
        }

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
