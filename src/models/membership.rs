use laravel::auth::policy;
use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::events::{MembershipEnded, MembershipFellBehind};
use crate::models::{AccessGrant, Payment, Tier, User};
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
    /// The lower tier the reader asked for. They go to it when the paid month is over,
    /// and `price` is already what that tier costs.
    pub next_tier_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub tier: BelongsTo<Tier>,
    #[belongs_to]
    pub next_tier: BelongsTo<Option<Tier>>,
}

impl Membership {
    /// How long a reader keeps their tier while Stripe collects a payment that is due.
    const GRACE_DAYS: i64 = 3;

    /// The states Stripe gives a subscription that has not come to an end.
    const RUNNING: [&str; 3] = ["active", "trialing", "past_due"];

    /// The states of a subscription whose first payment never came through.
    const NEVER_PAID: [&str; 2] = ["incomplete", "incomplete_expired"];

    /// Memberships that have not come to an end.
    pub fn is_running() -> Condition {
        Membership::status.is_in(Self::RUNNING)
    }

    /// Memberships that a reader paid for at least once.
    pub fn has_started() -> Condition {
        Membership::status.is_not_in(Self::NEVER_PAID)
    }

    pub fn runs(&self) -> bool {
        Self::RUNNING.contains(&self.status.as_str())
    }

    /// The payment for the month the membership is in, or was in last.
    pub async fn newest_payment(&self) -> laravel::Result<Option<Payment>> {
        Payment::query()
            .filter(Payment::membership_id.eq(self.id))
            .order_by(Payment::paid_at.desc())
            .order_by(Payment::id.desc())
            .first()
            .await
    }

    pub fn state(&self) -> MembershipState {
        if !self.runs() {
            MembershipState::Ended
        } else if self.cancel_at_period_end {
            MembershipState::Stopping
        } else if self.status == "past_due" {
            MembershipState::PaymentFailed
        } else {
            MembershipState::Running
        }
    }

    /// Brings a membership, and the tier it gives, in line with what Stripe says about its subscription.
    ///
    /// Gives nothing back for a subscription that this site did not start.
    pub async fn sync(subscription: &Subscription) -> laravel::Result<Option<Self>> {
        let Some(item) = subscription.items.data.first() else {
            return Ok(None);
        };
        let Some((user_id, tier_id, next_tier_id)) =
            Self::reader_and_tiers(subscription, item.current_period_start).await?
        else {
            return Ok(None);
        };

        let period_start = Timestamp::from_second(item.current_period_start)?;
        let period_end = Timestamp::from_second(item.current_period_end)?;
        let ended_at = subscription.ended_at.map(Timestamp::from_second).transpose()?;
        let before = Self::query()
            .filter(Self::stripe_subscription_id.eq(&subscription.id))
            .first()
            .await?;
        let was_behind = before.as_ref().is_some_and(|before| before.status == "past_due");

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
                next_tier_id: next_tier_id,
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

        // Stripe tries a failed payment several times. The reader hears about it the first time only.
        if subscription.status == "past_due" && !was_behind {
            MembershipFellBehind {
                membership_id: membership.id,
            }
            .dispatch()
            .await?;
        }

        if let Some(before) = before.filter(Self::runs)
            && !membership.runs()
        {
            MembershipEnded {
                membership_id: membership.id,
                why: Ending::of(&before, subscription),
            }
            .dispatch()
            .await?;
        }

        Ok(Some(membership))
    }

    /// The reader and the tier that are written on the subscription, when both still exist, and the
    /// lower tier the reader goes to later. Once the paid month in which they asked for it is over,
    /// that lower tier is the one they have.
    async fn reader_and_tiers(
        subscription: &Subscription,
        period_start: i64,
    ) -> laravel::Result<Option<(u64, u64, Option<u64>)>> {
        let metadata = &subscription.metadata;
        let number = |text: &Option<String>| text.as_deref().and_then(|text| text.parse::<i64>().ok());
        let id = |text: &Option<String>| number(text).and_then(|id| u64::try_from(id).ok());
        let (Some(user_id), Some(mut tier_id)) = (id(&metadata.user_id), id(&metadata.tier_id)) else {
            return Ok(None);
        };

        let mut next_tier_id = None;

        if let (Some(next), Some(from)) = (id(&metadata.next_tier_id), number(&metadata.next_tier_from))
            && Tier::query().filter(Tier::id.eq(next)).exists().await?
        {
            if period_start >= from {
                tier_id = next;
            } else {
                next_tier_id = Some(next);
            }
        }

        let known = User::query().filter(User::id.eq(user_id)).exists().await?
            && Tier::query().filter(Tier::id.eq(tier_id)).exists().await?;

        Ok(known.then_some((user_id, tier_id, next_tier_id)))
    }
}

/// Why a membership came to an end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// Stripe gave up on a payment that kept failing.
    PaymentsFailed,
    /// The reader stopped, and the month they paid for is over.
    Stopped,
    /// Anything else, such as someone ending it at Stripe.
    Other,
}

impl Ending {
    /// Reads the reason from what Stripe says about the subscription that ended and
    /// from the membership as it was before.
    fn of(before: &Membership, subscription: &Subscription) -> Self {
        let reason = subscription
            .cancellation_details
            .as_ref()
            .and_then(|details| details.reason.as_deref());

        // Stripe can also leave a subscription that it gave up on as unpaid.
        if reason == Some("payment_failed") || subscription.status == "unpaid" {
            Self::PaymentsFailed
        } else if before.cancel_at_period_end {
            Self::Stopped
        } else {
            Self::Other
        }
    }
}

/// Where a membership stands, the way a reader is told about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MembershipState {
    Running,
    /// The reader stopped. The membership ends when the paid month is over.
    Stopping,
    /// The payment for this month has not come through yet.
    PaymentFailed,
    Ended,
}

pub struct MembershipPolicy;

#[policy]
impl MembershipPolicy {
    pub async fn update(user: &User, membership: &Membership) -> laravel::Result<bool> {
        Ok(membership.user_id == user.id)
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
