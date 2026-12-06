use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Membership, Tier, User};

/// A reader has a tier, until a moment or without an end.
#[model]
pub struct AccessGrant {
    pub id: u64,
    pub user_id: u64,
    pub tier_id: u64,
    pub ends_at: Option<Timestamp>,
    /// The membership that gives this tier. A tier given by hand has none.
    pub membership_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub tier: BelongsTo<Tier>,
    #[belongs_to]
    pub membership: BelongsTo<Option<Membership>>,
}

impl AccessGrant {
    /// Grants that have not ended.
    pub fn is_current() -> Condition {
        AccessGrant::ends_at.is_null() | AccessGrant::ends_at.gt(laravel::now().timestamp())
    }

    pub fn has_ended(&self) -> bool {
        self.ends_at.is_some_and(|end| end <= laravel::now().timestamp())
    }
}

#[factory(AccessGrant)]
pub struct AccessGrantFactory;

impl AccessGrantFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<AccessGrant> {
        create!(AccessGrant {
            user: User::factory(),
            tier: Tier::factory(),
        })
    }
}
