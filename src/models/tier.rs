use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{AccessGrant, Membership, User, Writer};

/// A level of support that a writer offers to readers.
#[model]
pub struct Tier {
    pub id: u64,
    pub writer_id: u64,
    pub name: String,
    pub description: Option<String>,
    /// Orders the tiers of a writer. A higher level reads everything a lower one can.
    pub level: i32,
    /// What a month costs, in cents. A tier without a price is only given by hand.
    pub price: Option<u32>,
    pub currency: Option<String>,
    pub stripe_product_id: Option<String>,
    /// What a member gets with every month they pay for, to put into the chapter goals of the writer.
    #[default]
    pub points: u32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub writer: BelongsTo<Writer>,
    #[has_many]
    pub access_grants: HasMany<AccessGrant>,
    #[has_many]
    pub memberships: HasMany<Membership>,
}

impl Tier {
    /// The lowest tier of a writer that a reader can pay for, counted from a level up.
    pub async fn for_sale_from(writer_id: u64, level: i32) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::writer_id.eq(writer_id) & Self::level.ge(level) & Self::price.is_not_null())
            .order_by(Self::level)
            .first()
            .await
    }

    /// Whether a writer offers the tier with this id.
    pub async fn is_offered_by(id: u64, writer_id: u64) -> laravel::Result<bool> {
        Self::query()
            .filter(Self::id.eq(id) & Self::writer_id.eq(writer_id))
            .exists()
            .await
    }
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
