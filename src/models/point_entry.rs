use laravel::db::{self, Condition};
use laravel::model::{BelongsTo, Faker, FoundOrCreated, IntoCreate, create, factory, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Goal, Membership, Payment, Tier, User, Writer};
use crate::support::stripe;

/// Why the points of a reader went up or down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PointChange {
    /// A paid month of a membership brought the points of its tier.
    Earned,
    /// The payment for that month went back, and so did the points of it that were not used.
    TakenBack,
    /// The reader put the points into a chapter goal.
    Spent,
    /// The writer cancelled that goal, and the points came back.
    Returned,
}

/// A line in the list of points a reader has with a writer. Points only fill the chapter goals of
/// that writer. A line is written once: of points that came in, only what is left to use changes.
#[model]
pub struct PointEntry {
    pub id: u64,
    pub user_id: u64,
    pub writer_id: u64,
    pub kind: PointChange,
    /// Above zero for points that came in, below zero for points that went.
    pub amount: i32,
    /// What is left to use of points that came in.
    #[default]
    pub remaining: u32,
    /// When what is left of points that came in runs out.
    pub expires_at: Option<Timestamp>,
    /// The paid month the points came with, or the refunded one they were taken back for.
    pub payment_id: Option<u64>,
    /// The goal that points went into, or came back from when it was cancelled.
    /// Empty again when that goal was deleted afterwards.
    pub goal_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub writer: BelongsTo<Writer>,
    #[belongs_to]
    pub payment: BelongsTo<Option<Payment>>,
    #[belongs_to]
    pub goal: BelongsTo<Option<Goal>>,
}

impl PointEntry {
    /// How long points can be used after they came in.
    const MONTHS_TO_USE: i64 = 3;

    /// Points that came in and can still be used.
    pub fn is_usable() -> Condition {
        Self::remaining.gt(0) & Self::expires_at.gt(laravel::now().timestamp())
    }

    /// How many of the points of this entry can still be used.
    pub fn usable(&self) -> u32 {
        match self.expires_at {
            Some(at) if !at.is_past() => self.remaining,
            _ => 0,
        }
    }

    /// The moment points that come in now run out.
    pub fn runs_out_at() -> Timestamp {
        laravel::now().plus(Self::MONTHS_TO_USE.months()).timestamp()
    }

    /// How many points a reader can use with a writer.
    pub async fn balance(user_id: u64, writer_id: u64) -> laravel::Result<u32> {
        let balance: Option<i64> = Self::query()
            .filter(Self::user_id.eq(user_id) & Self::writer_id.eq(writer_id))
            .filter(Self::is_usable())
            .sum(Self::remaining)
            .await?;

        Ok(balance
            .and_then(|balance| u32::try_from(balance).ok())
            .unwrap_or_default())
    }

    /// Gives a reader the points of their tier for a month of a membership they paid for.
    /// Does nothing the second time, and nothing for a payment that went back.
    pub async fn earn(payment: &Payment) -> laravel::Result<Option<Self>> {
        let (Some(user_id), Some(membership)) = (payment.user_id, payment.membership().first().await?) else {
            return Ok(None);
        };
        let gives_points = Tier::query()
            .filter(Tier::writer_id.eq(payment.writer_id) & Tier::points.gt(0))
            .exists()
            .await?;

        if !gives_points {
            return Ok(None);
        }

        // Stripe can know more than its events have told this site, such as a change of tier
        // that this payment was already for.
        let subscription = stripe::subscription(&membership.stripe_subscription_id).await?;
        let Some(membership) = Membership::sync(&subscription).await? else {
            return Ok(None);
        };
        let tier = membership.tier().first_or_fail().await?;

        if tier.points == 0 || payment.refunded().await? >= payment.amount {
            return Ok(None);
        }

        let earned = Self::first_or_create(
            Self::payment_id.eq(payment.id) & Self::kind.eq(PointChange::Earned),
            create!(PointEntry {
                user_id: user_id,
                writer_id: tier.writer_id,
                amount: tier.points.cast_signed(),
                remaining: tier.points,
                expires_at: Some(Self::runs_out_at()),
                ..
            }),
        )
        .found_or_created()
        .await?;

        Ok(match earned {
            FoundOrCreated::Created(earned) => Some(earned),
            FoundOrCreated::Found(_) => None,
        })
    }

    /// Takes back what a reader has not used of the points that came with a payment.
    /// Points that went into a goal stay there.
    pub async fn take_back_unused(payment: &Payment) -> laravel::Result<()> {
        db::transaction(async |_| {
            let earned = Self::query()
                .filter(Self::payment_id.eq(payment.id) & Self::kind.eq(PointChange::Earned))
                .filter(Self::is_usable())
                .lock_for_update()
                .first()
                .await?;
            let Some(mut earned) = earned else {
                return Ok(());
            };

            create!(PointEntry {
                user_id: earned.user_id,
                writer_id: earned.writer_id,
                kind: PointChange::TakenBack,
                amount: -earned.remaining.cast_signed(),
                payment_id: Some(payment.id),
            })
            .await?;

            update!(earned { remaining: 0_u32 }).await
        })
        .await
    }

    /// Takes points of a reader for a goal, the ones that run out first before the others.
    /// Says no when the reader has fewer points with the writer of the goal. It counts on a
    /// transaction around it, which keeps the points it reads until they are taken.
    pub async fn spend(user_id: u64, writer_id: u64, points: u32, goal: &Goal) -> laravel::Result<bool> {
        let mut usable = Self::query()
            .filter(Self::user_id.eq(user_id) & Self::writer_id.eq(writer_id))
            .filter(Self::is_usable())
            .order_by(Self::expires_at)
            .order_by(Self::id)
            .lock_for_update()
            .get()
            .await?;

        if points == 0 || usable.iter().map(|entry| entry.remaining).sum::<u32>() < points {
            return Ok(false);
        }

        let mut left = points;

        for entry in &mut usable {
            let part = entry.remaining.min(left);

            if part == 0 {
                break;
            }

            update!(entry { remaining -= part }).await?;
            left -= part;
        }

        create!(PointEntry {
            user_id: user_id,
            writer_id: writer_id,
            kind: PointChange::Spent,
            amount: -points.cast_signed(),
            goal_id: Some(goal.id),
        })
        .await?;

        Ok(true)
    }

    /// Gives a reader the points back that they put into a goal that was cancelled.
    /// They count as new, so the reader has the full time to use them again.
    pub async fn give_back(user_id: u64, writer_id: u64, points: u32, goal_id: u64) -> laravel::Result<Self> {
        create!(PointEntry {
            user_id: user_id,
            writer_id: writer_id,
            kind: PointChange::Returned,
            amount: points.cast_signed(),
            remaining: points,
            expires_at: Some(Self::runs_out_at()),
            goal_id: Some(goal_id),
        })
        .await
    }
}

#[factory(PointEntry)]
pub struct PointEntryFactory;

impl PointEntryFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<PointEntry> {
        create!(PointEntry {
            user: User::factory(),
            writer: Writer::factory(),
            kind: PointChange::Earned,
            amount: 5,
            remaining: 5_u32,
            expires_at: Some(PointEntry::runs_out_at()),
        })
    }
}
