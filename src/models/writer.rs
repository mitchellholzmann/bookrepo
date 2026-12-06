use laravel::model::{
    BelongsTo, Changes, Draft, Faker, HasMany, HasManyThrough, Hooks, IntoCreate, create, factory, model,
};
use laravel::time::Timestamp;
use spatie_medialibrary::{Collection, Conversion, Fit, MediaLibrary, ModelRef};
use spatie_sluggable::SlugOptions;

use crate::models::{AccessGrant, Post, Story, Tier, User};

#[model(hooks)]
pub struct Writer {
    pub id: u64,
    pub user_id: u64,
    pub pen_name: String,
    pub slug: Option<String>,
    pub bio: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[has_many]
    pub stories: HasMany<Story>,
    #[has_many]
    pub posts: HasMany<Post>,
    #[has_many]
    pub tiers: HasMany<Tier>,
    #[has_many_through(Writer::tiers, Tier::access_grants)]
    pub access_grants: HasManyThrough<AccessGrant>,
}

impl Writer {
    pub const AVATARS: &str = "avatar";
    const SQUARE_AVATAR: &str = "square";

    // The slug is part of the address of the writer's page, so it stays the
    // same when the pen name changes.
    fn slug_options() -> SlugOptions<Self> {
        SlugOptions::create(Self::slug)
            .generate_slugs_from(Self::pen_name)
            .do_not_generate_slugs_on_update()
    }

    /// A new tier is placed above the ones that are there.
    pub async fn next_tier_level(&self) -> laravel::Result<i32> {
        let highest = self.tiers().max(Tier::level).await?;

        Ok(highest.unwrap_or(0) + 1)
    }

    pub fn avatars() -> Collection {
        Collection::new(Self::AVATARS)
            .single_file()
            .accepts_mime_types(["image/jpeg", "image/png"])
            .conversion(
                Conversion::new(Self::SQUARE_AVATAR)
                    .fit(Fit::Crop, 400, 400)
                    .non_queued()
                    .non_optimized(),
            )
    }

    pub fn media_owner(&self) -> laravel::Result<ModelRef> {
        Ok(ModelRef::from_model(self)?)
    }

    pub async fn avatar_url(&self) -> laravel::Result<Option<String>> {
        let library = laravel::resolve::<MediaLibrary>().await?;
        let url = library
            .get_first_media_url(&self.media_owner()?, Self::AVATARS, Self::SQUARE_AVATAR)
            .await?;

        Ok(Some(url).filter(|url| !url.is_empty()))
    }
}

impl Hooks for Writer {
    async fn creating(writer: &mut Draft<Self>) -> laravel::Result<()> {
        Self::slug_options().on_create(writer).await
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        Self::slug_options().on_update(self, changes).await
    }

    async fn deleting(&self) -> laravel::Result<()> {
        // The database would remove the stories by itself, but without
        // running their hooks, which would leave their covers behind.
        for story in self.stories().get().await? {
            story.delete().await?;
        }

        let library = laravel::resolve::<MediaLibrary>().await?;

        Ok(library.delete_owner(&self.media_owner()?, false).await?)
    }
}

#[factory(Writer)]
pub struct WriterFactory;

impl WriterFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Writer> {
        create!(Writer {
            user: User::factory(),
            pen_name: fake.name(),
            bio: fake.paragraph(),
        })
    }
}
