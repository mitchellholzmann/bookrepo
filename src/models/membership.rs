use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::models::{AccessGrant, Tier, User};
use crate::support::stripe::Subscription;

/// A reader pays a writer every month and has one of the writer's tiers for it.
#[model]
pub struct Membership {
    pub id: u64,
    pub user_id: u64,
    pub tier_id: u64,
    pub stripe_subscription_id: String,
    /// The state Stripe gives the subscription, such as `active`, `past_due` or `canceled`.
    pub status: String,
    pub price: u32,
    pub currency: String,
    /// When the paid month ends and the next payment is due.
    pub renews_at: Option<Timestamp>,
    /// The reader stopped. The membership ends when the paid month is over.
    #[default]
    pub cancel_at_period_end: bool,
    pub ended_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub tier: BelongsTo<Tier>,
}

impl Membership {
    /// How long a reader keeps their tier while Stripe collects a payment that is due.
    const GRACE_DAYS: i64 = 3;

    /// Memberships that have not come to an end.
    pub fn is_running() -> Condition {
        Membership::status.is_in(["active", "trialing", "past_due"])
    }

    /// Brings a membership, and the tier it gives, in line with what Stripe says about its subscription.
    ///
    /// Gives nothing back for a subscription that this site did not start.
    pub async fn sync(subscription: &Subscription) -> laravel::Result<Option<Self>> {
        let Some(item) = subscription.items.data.first() else {
            return Ok(None);
        };
        let Some((user_id, tier_id)) = Self::reader_and_tier(subscription).await? else {
            return Ok(None);
        };

        let period_start = Timestamp::from_second(item.current_period_start)?;
        let period_end = Timestamp::from_second(item.current_period_end)?;
        let ended_at = subscription.ended_at.map(Timestamp::from_second).transpose()?;

        let membership = Self::update_or_create(
            Self::stripe_subscription_id.eq(&subscription.id),
            create!(Membership {
                user_id: user_id,
                tier_id: tier_id,
                status: &subscription.status,
                price: item.price.unit_amount,
                currency: &item.price.currency,
                renews_at: Some(period_end),
                cancel_at_period_end: subscription.cancel_at_period_end,
                ended_at: ended_at,
                ..
            }),
        )
        .await?;

        let grace = Self::GRACE_DAYS.days();
        let access_ends_at = match subscription.status.as_str() {
            "active" | "trialing" => period_end.plus(grace),
            // The payment for the month that just started has failed. Stripe tries again for a while.
            "past_due" => period_start.plus(grace),
            _ => ended_at.unwrap_or_else(|| laravel::now().timestamp()),
        };

        AccessGrant::update_or_create(
            AccessGrant::membership_id.eq(membership.id),
            create!(AccessGrant {
                user_id: user_id,
                tier_id: tier_id,
                ends_at: Some(access_ends_at),
                ..
            }),
        )
        .await?;

        Ok(Some(membership))
    }

    /// The reader and the tier that were written on the subscription when it started, when both still exist.
    async fn reader_and_tier(subscription: &Subscription) -> laravel::Result<Option<(u64, u64)>> {
        let id = |text: &Option<String>| text.as_deref().and_then(|text| text.parse::<u64>().ok());
        let (Some(user_id), Some(tier_id)) = (id(&subscription.metadata.user_id), id(&subscription.metadata.tier_id))
        else {
            return Ok(None);
        };

        let known = User::query().filter(User::id.eq(user_id)).exists().await?
            && Tier::query().filter(Tier::id.eq(tier_id)).exists().await?;

        Ok(known.then_some((user_id, tier_id)))
    }
}

#[factory(Membership)]
pub struct MembershipFactory;

impl MembershipFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Membership> {
        create!(Membership {
            user: User::factory(),
            tier: Tier::factory(),
            stripe_subscription_id: format!("sub_{}", fake.uuid()),
            status: "active",
            price: 500_u32,
            currency: "usd",
            renews_at: Some(laravel::now().plus(20.days()).timestamp()),
        })
    }
}
