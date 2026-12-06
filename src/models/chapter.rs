use laravel::db::{self, Condition};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{PublishState, Story};

#[model]
pub struct Chapter {
    pub id: u64,
    pub story_id: u64,
    pub position: i32,
    pub title: String,
    pub body: String,
    pub published_at: Option<Timestamp>,
    /// When the followers of the story were told that the chapter is out.
    pub announced_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub story: BelongsTo<Story>,
}

impl Chapter {
    pub fn publish_state(&self) -> PublishState {
        PublishState::of(self.published_at)
    }

    /// Chapters that readers can open.
    pub fn is_out() -> Condition {
        Chapter::published_at.le(laravel::now().timestamp())
    }
}

/// A chapter as a line in a list, without its text.
#[derive(db::FromRow, Serialize)]
pub struct ChapterLine {
    pub id: u64,
    pub title: String,
    pub published_at: Option<Timestamp>,
}

#[factory(Chapter)]
pub struct ChapterFactory;

impl ChapterFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Chapter> {
        create!(Chapter {
            story: Story::factory(),
            position: 1,
            title: fake.sentence(),
            body: format!("<p>{}</p>", fake.paragraph()),
        })
    }
}
