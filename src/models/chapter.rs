use laravel::db::{self, Condition};
use laravel::model::{BelongsTo, Faker, HasOne, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Goal, PublishState, Story, Tier};

#[model]
pub struct Chapter {
    pub id: u64,
    pub story_id: u64,
    pub position: i32,
    pub title: String,
    pub body: String,
    pub published_at: Option<Timestamp>,
    /// Open to everyone once it is out, whatever the early access of the story says.
    #[default]
    pub always_open: bool,
    /// Kept for readers with this tier or a higher one.
    pub minimum_tier_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub story: BelongsTo<Story>,
    #[belongs_to]
    pub minimum_tier: BelongsTo<Option<Tier>>,
    /// The goal this chapter came from, when readers brought it together.
    #[has_one]
    pub goal: HasOne<Option<Goal>>,
}

impl Chapter {
    pub fn publish_state(&self) -> PublishState {
        PublishState::of(self.published_at)
    }

    pub fn access(&self) -> ChapterAccess {
        match (self.minimum_tier_id, self.always_open) {
            (Some(_), _) => ChapterAccess::Tier,
            (None, true) => ChapterAccess::Open,
            (None, false) => ChapterAccess::Story,
        }
    }

    /// Chapters that readers can open.
    pub fn is_out() -> Condition {
        Chapter::published_at.le(laravel::now().timestamp())
    }
}

/// Who can open a chapter that is out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ChapterAccess {
    /// Whoever the early access of the story lets in.
    #[default]
    Story,
    /// Everyone.
    Open,
    /// Readers with a tier the writer picked, or a higher one.
    Tier,
}

/// A chapter as a line in a list, without its text.
#[derive(Clone, db::FromRow, Serialize)]
pub struct ChapterLine {
    pub id: u64,
    pub title: String,
    pub published_at: Option<Timestamp>,
    #[serde(skip)]
    pub always_open: bool,
    /// The level and the name of the tier the chapter is kept for.
    #[serde(skip)]
    pub minimum_level: Option<i32>,
    #[serde(skip)]
    pub minimum_tier: Option<String>,
}

impl ChapterLine {
    /// Whether the early access of the story decides who can open the chapter.
    pub fn follows_story(&self) -> bool {
        !self.always_open && self.minimum_level.is_none()
    }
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
