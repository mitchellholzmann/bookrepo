use laravel::auth::policy;
use laravel::db::{self, Builder, col};
use laravel::model::{BelongsTo, Changes, Draft, Faker, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::Serialize;
use spatie_sluggable::SlugOptions;

use crate::models::{PublishState, User, Writer};

#[model(hooks)]
pub struct Post {
    pub id: u64,
    pub writer_id: u64,
    pub title: String,
    pub slug: Option<String>,
    pub body: String,
    pub published_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub writer: BelongsTo<Writer>,
}

impl Post {
    // The slug is part of the address of the post's page, so it stays the
    // same when the title changes.
    fn slug_options() -> SlugOptions<Self> {
        SlugOptions::create(Self::slug)
            .generate_slugs_from(Self::title)
            .do_not_generate_slugs_on_update()
    }

    pub fn publish_state(&self) -> PublishState {
        PublishState::of(self.published_at)
    }
}

impl Hooks for Post {
    async fn creating(post: &mut Draft<Self>) -> laravel::Result<()> {
        Self::slug_options().on_create(post).await
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        Self::slug_options().on_update(self, changes).await
    }
}

/// A post as a line in a list, without its text.
#[derive(db::FromRow, Serialize)]
pub struct PostLine {
    pub title: String,
    pub slug: Option<String>,
    pub published_at: Option<Timestamp>,
}

impl PostLine {
    /// The posts readers can open, newest first.
    pub fn out() -> Builder {
        db::table("posts")
            .select(["title", "slug", "published_at"])
            .filter(col("published_at").le(laravel::now().timestamp()))
            .order_by(col("published_at").desc())
            .order_by(col("id").desc())
    }
}

pub struct PostPolicy;

#[policy]
impl PostPolicy {
    pub async fn update(user: &User, post: &Post) -> laravel::Result<bool> {
        Self::is_written_by(user, post).await
    }

    pub async fn delete(user: &User, post: &Post) -> laravel::Result<bool> {
        Self::is_written_by(user, post).await
    }
}

impl PostPolicy {
    async fn is_written_by(user: &User, post: &Post) -> laravel::Result<bool> {
        user.writer().filter(Writer::id.eq(post.writer_id)).exists().await
    }
}

#[factory(Post)]
pub struct PostFactory;

impl PostFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Post> {
        create!(Post {
            writer: Writer::factory(),
            title: fake.sentence(),
            body: format!("<p>{}</p>", fake.paragraph()),
        })
    }
}
