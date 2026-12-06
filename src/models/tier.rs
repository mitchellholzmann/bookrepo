use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{User, Writer};

/// A level of support that a writer offers to readers.
#[model]
pub struct Tier {
    pub id: u64,
    pub writer_id: u64,
    pub name: String,
    pub description: Option<String>,
    /// Orders the tiers of a writer. A higher level reads everything a lower one can.
    pub level: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub writer: BelongsTo<Writer>,
}

pub struct TierPolicy;

#[policy]
impl TierPolicy {
    pub async fn update(user: &User, tier: &Tier) -> laravel::Result<bool> {
        Self::is_offered_by(user, tier).await
    }

    pub async fn delete(user: &User, tier: &Tier) -> laravel::Result<bool> {
        Self::is_offered_by(user, tier).await
    }
}

impl TierPolicy {
    async fn is_offered_by(user: &User, tier: &Tier) -> laravel::Result<bool> {
        user.writer().filter(Writer::id.eq(tier.writer_id)).exists().await
    }
}

#[factory(Tier)]
pub struct TierFactory;

impl TierFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Tier> {
        create!(Tier {
            writer: Writer::factory(),
            name: fake.word(),
            level: 1,
        })
    }
}
