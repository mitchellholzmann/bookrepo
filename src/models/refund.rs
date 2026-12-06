use laravel::db;
use laravel::model::{BelongsTo, Faker, FoundOrCreated, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::events::RefundGiven;
use crate::models::{Goal, Membership, Payment, PointEntry, Share};
use crate::support::stripe;

/// Money that went back to the person who paid it. A refund is a record of its own:
/// the payment it gives back stays as it was written.
#[model]
pub struct Refund {
    pub id: u64,
    pub payment_id: u64,
    /// A refund can give back less than was paid.
    pub amount: u32,
    pub currency: String,
    pub stripe_refund_id: String,
    pub refunded_at: Timestamp,
    /// The goal that was cancelled, when that is why the money went back.
    pub goal_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub payment: BelongsTo<Payment>,
    #[belongs_to]
    pub goal: BelongsTo<Option<Goal>>,
}

impl Refund {
    /// Writes down a refund that Stripe reports. Gives nothing for a payment this site does not know.
    pub async fn record(refund: &stripe::Refund) -> laravel::Result<Option<Self>> {
        if !refund.goes_through() {
            return Ok(None);
        }
        let Some(payment_intent) = &refund.payment_intent else {
            return Ok(None);
        };
        let Some(payment) = Payment::known_at_stripe_as(payment_intent).await? else {
            return Ok(None);
        };

        Self::record_for(&payment, refund).await
    }

    /// Writes down a refund of a payment, and takes back what the payment was for once all of it
    /// went back. Gives the refund back the first time only, and nothing for one that did not go through.
    pub async fn record_for(payment: &Payment, refund: &stripe::Refund) -> laravel::Result<Option<Self>> {
        if !refund.goes_through() {
            return Ok(None);
        }

        // A refund for a cancelled goal says which goal, and which share of the contribution it gives back.
        let share_of_goal = refund.metadata.share_of_goal();
        let goal = match share_of_goal {
            Some((goal, _)) => Goal::find(goal).await?,
            None => None,
        };

        // Together or not at all, so that a refund that could not be finished is done again next time.
        db::transaction(async |_| {
            let recorded = Self::first_or_create(
                Self::stripe_refund_id.eq(&refund.id),
                create!(Refund {
                    payment_id: payment.id,
                    amount: refund.amount,
                    currency: &refund.currency,
                    refunded_at: Timestamp::from_second(refund.created)?,
                    goal_id: goal.as_ref().map(|goal| goal.id),
                    ..
                }),
            )
            .found_or_created()
            .await?;

            let FoundOrCreated::Created(recorded) = recorded else {
                return Ok(None);
            };

            // What went back counts for the goal no more.
            if let (Some((goal, share)), Some(contribution)) = (share_of_goal, payment.contribution_id) {
                Share::query()
                    .filter(Share::id.eq(share))
                    .filter(Share::goal_id.eq(goal))
                    .filter(Share::contribution_id.eq(contribution))
                    .delete()
                    .await?;
            }

            if payment.refunded().await? >= payment.amount {
                Self::take_back_what_was_paid_for(payment).await?;
            }

            RefundGiven { refund_id: recorded.id }.dispatch().await?;

            Ok(Some(recorded))
        })
        .await
    }

    async fn take_back_what_was_paid_for(payment: &Payment) -> laravel::Result<()> {
        if let Some(mut purchase) = payment.purchase().first().await? {
            purchase.take_back().await?;
        }

        if let Some(mut contribution) = payment.contribution().first().await? {
            contribution.take_back().await?;
        }

        PointEntry::take_back_unused(payment).await?;

        // A reader does not keep a month they got back.
        if let Some(membership) = payment.membership_it_keeps_running().await? {
            Membership::sync(&stripe::end_subscription(&membership.stripe_subscription_id).await?).await?;
        }

        Ok(())
    }
}

#[factory(Refund)]
pub struct RefundFactory;

impl RefundFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Refund> {
        create!(Refund {
            payment: Payment::factory(),
            amount: 500_u32,
            currency: "usd",
            stripe_refund_id: format!("re_{}", fake.uuid()),
            refunded_at: laravel::now().timestamp(),
        })
    }
}
