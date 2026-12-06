use std::collections::HashSet;

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Chapter, Story, User};

/// A chapter or a whole story that a reader paid for once and reads for good.
/// What was paid is kept as the payment of the purchase.
#[model]
pub struct Purchase {
    pub id: u64,
    pub user_id: u64,
    pub story_id: u64,
    /// Empty when the whole story was bought.
    pub chapter_id: Option<u64>,
    pub stripe_checkout_session_id: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub story: BelongsTo<Story>,
    #[belongs_to]
    pub chapter: BelongsTo<Option<Chapter>>,
}

impl Purchase {
    /// What a reader bought of a story.
    pub async fn of(reader: &User, story: &Story) -> laravel::Result<Bought> {
        let purchases = Self::query()
            .filter(Self::user_id.eq(reader.id) & Self::story_id.eq(story.id))
            .get()
            .await?;

        Ok(Bought {
            story: purchases.iter().any(|purchase| purchase.chapter_id.is_none()),
            chapters: purchases.iter().filter_map(|purchase| purchase.chapter_id).collect(),
        })
    }
}

impl Story {
    /// Whether a reader bought this story or one of its chapters.
    pub async fn is_bought(&self) -> laravel::Result<bool> {
        Purchase::query().filter(Purchase::story_id.eq(self.id)).exists().await
    }
}

impl Chapter {
    /// Whether a reader bought this chapter by itself.
    pub async fn is_bought(&self) -> laravel::Result<bool> {
        Purchase::query()
            .filter(Purchase::chapter_id.eq(self.id))
            .exists()
            .await
    }
}

/// What a reader bought of one story: all of it, or some of its chapters.
#[derive(Default)]
pub struct Bought {
    pub story: bool,
    pub chapters: HashSet<u64>,
}

impl Bought {
    pub fn covers(&self, chapter_id: u64) -> bool {
        self.story || self.chapters.contains(&chapter_id)
    }
}

#[factory(Purchase)]
pub struct PurchaseFactory;

impl PurchaseFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Purchase> {
        create!(Purchase {
            user: User::factory(),
            story: Story::factory(),
            stripe_checkout_session_id: format!("cs_test_{}", fake.uuid()),
        })
    }
}
