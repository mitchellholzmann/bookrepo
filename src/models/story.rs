use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use spatie_sluggable::{SlugOptions, slug_hooks};

use crate::models::{User, Writer};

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
}

impl Story {
    // The slug is part of the address of the story's page, so it stays the
    // same when the title changes.
    fn slug_options() -> SlugOptions<Self> {
        SlugOptions::create(Self::slug)
            .generate_slugs_from(Self::title)
            .do_not_generate_slugs_on_update()
    }
}

slug_hooks!(Story, Story::slug_options());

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
