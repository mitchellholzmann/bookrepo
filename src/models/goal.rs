use std::ops::RangeInclusive;

use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Chapter, Share, Story};

/// An amount a writer asks for an extra chapter of a story, which readers bring together.
#[model]
pub struct Goal {
    pub id: u64,
    pub story_id: u64,
    /// Orders the goals of a story. Only the first one collects money.
    pub position: i32,
    pub title: String,
    pub description: Option<String>,
    /// What the chapter costs, in cents.
    pub target: u32,
    /// The least a reader can put in at once, in cents.
    pub minimum: u32,
    pub currency: String,
    /// Set when readers brought the whole amount together. A funded goal collects no more.
    pub funded_at: Option<Timestamp>,
    /// The chapter that came from a funded goal. The writer says which one it is.
    pub chapter_id: Option<u64>,
    /// Set when the writer cancelled the goal. What readers gave for it goes back to them.
    pub cancelled_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub story: BelongsTo<Story>,
    #[belongs_to]
    pub chapter: BelongsTo<Option<Chapter>>,
    /// The parts of contributions that count for this goal.
    #[has_many]
    pub shares: HasMany<Share>,
}

impl Goal {
    /// The lowest and the highest amount a writer can ask for, in cents.
    pub const TARGETS: RangeInclusive<u32> = 100..=9_999_999;
}

#[factory(Goal)]
pub struct GoalFactory;

impl GoalFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Goal> {
        create!(Goal {
            story: Story::factory(),
            position: 1,
            title: fake.sentence(),
            target: 5000_u32,
            minimum: 100_u32,
            currency: "usd",
        })
    }
}
