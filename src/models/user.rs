use laravel::auth::{Authenticatable, MustVerifyEmail, RememberToken};
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{BelongsToMany, Faker, HasMany, HasOne, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{AccessGrant, Membership, Story, Tier, Writer};

#[model]
#[derive(Authenticatable, MustVerifyEmail)]
pub struct User {
    pub id: u64,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    #[serde(skip)]
    pub stripe_customer_id: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_one]
    pub writer: HasOne<Option<Writer>>,
    #[belongs_to_many(table = "follows")]
    pub followed_stories: BelongsToMany<Story>,
    #[has_many]
    pub access_grants: HasMany<AccessGrant>,
    #[has_many]
    pub memberships: HasMany<Membership>,
}

impl User {
    pub async fn follows(&self, story: &Story) -> laravel::Result<bool> {
        self.followed_stories()
            .query()
            .filter(Story::id.eq(story.id))
            .exists()
            .await
    }

    /// The highest tier this reader has with a writer at the moment.
    pub async fn tier_with(&self, writer_id: u64) -> laravel::Result<Option<Tier>> {
        Tier::query()
            .filter(Tier::writer_id.eq(writer_id))
            .has_where(
                Tier::access_grants,
                AccessGrant::user_id.eq(self.id) & AccessGrant::is_current(),
            )
            .order_by(Tier::level.desc())
            .first()
            .await
    }

    /// Whether this reader pays a writer for a membership that has not come to an end.
    pub async fn is_member_of(&self, writer_id: u64) -> laravel::Result<bool> {
        Ok(self.membership_with(writer_id).await?.is_some())
    }

    /// The membership this reader pays a writer for, when it has not come to an end.
    pub async fn membership_with(&self, writer_id: u64) -> laravel::Result<Option<Membership>> {
        self.memberships()
            .filter(Membership::is_running())
            .has_where(Membership::tier, Tier::writer_id.eq(writer_id))
            .first()
            .await
    }
}

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email).with_name(&user.name)
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }
}
