use laravel::db::{self, col};
use laravel::model::{BelongsTo, Faker, FoundOrCreated, HasMany, IntoCreate, create, factory, model, update};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::events::{ContributionReceived, PointsReturned};
use crate::jobs::RefundShare;
use crate::models::{Chapter, Goal, Payment, PointEntry, Refund, Story, User};
use crate::support::stripe::{self, CheckoutSession};

/// What someone gave once for the chapter goals of a story: money, or the points of a reader.
/// What was paid is kept as the payment of the contribution, and the goals it counts for as its shares.
#[model]
pub struct Contribution {
    pub id: u64,
    pub story_id: u64,
    /// Empty for someone who was not logged in.
    pub user_id: Option<u64>,
    /// What the giver is called. Empty for someone who does not want to be named.
    pub name: Option<String>,
    /// Where the receipt goes.
    pub email: String,
    pub currency: String,
    /// The part that counts for no goal yet, in cents. It goes to the next goal that collects.
    pub waiting: u32,
    /// Empty for a contribution with points.
    pub stripe_checkout_session_id: Option<String>,
    /// How many points the contribution was made with, each counting as 1.00.
    /// A contribution with points has no payment, and brings the writer no money.
    #[default]
    pub points: u32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub story: BelongsTo<Story>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[has_many]
    pub shares: HasMany<Share>,
}

/// The part of a contribution that counts for one goal, in cents.
#[model(table = "contribution_shares")]
pub struct Share {
    pub id: u64,
    pub contribution_id: u64,
    pub goal_id: u64,
    pub amount: u32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub contribution: BelongsTo<Contribution>,
    #[belongs_to]
    pub goal: BelongsTo<Goal>,
}

impl Share {
    /// How many cents of a goal one point fills.
    pub const CENTS_PER_POINT: u32 = 100;

    /// Gives the money of this share back to who paid it, because its goal was cancelled.
    /// The share is gone once the refund is written down. Points go back to the reader they came from.
    pub async fn give_back(&self) -> laravel::Result<()> {
        let contribution = self.contribution().first_or_fail().await?;

        if contribution.points > 0 {
            return self.give_points_back(&contribution).await;
        }

        let payment = Payment::query()
            .filter(Payment::contribution_id.eq(self.contribution_id))
            .first_or_fail()
            .await?;
        // What went back before, by hand, does not go back twice.
        let left = payment.amount.saturating_sub(payment.refunded().await?);
        let amount = self.amount.min(left);

        if amount > 0 {
            let Some(payment_intent) = payment.stripe_payment().await? else {
                return Err(laravel::Error::msg(
                    "Stripe does not know the payment of this contribution",
                ));
            };

            match stripe::refund_share(&payment_intent, amount, self).await? {
                Some(refund) => {
                    Refund::record_for(&payment, &refund).await?;
                }
                // Stripe refuses when the money went back there before. What it has is taken over.
                None => {
                    for refund in stripe::refunds_of(&payment_intent).await? {
                        Refund::record_for(&payment, &refund).await?;
                    }
                }
            }

            if payment.refunded().await? < payment.amount && Self::find(self.id).await?.is_some() {
                return Err(laravel::Error::msg(
                    "Stripe did not give this share of a contribution back",
                ));
            }
        }

        Self::query().filter(Self::id.eq(self.id)).delete().await?;

        Ok(())
    }

    /// Gives the points of this share back, once, and tells the reader until when they can use them.
    async fn give_points_back(&self, contribution: &Contribution) -> laravel::Result<()> {
        let Some(user_id) = contribution.user_id else {
            return Err(laravel::Error::msg("A contribution with points has no reader"));
        };
        let story = contribution.story().first_or_fail().await?;

        let returned = db::transaction(async |_| {
            let share = Self::query()
                .filter(Self::id.eq(self.id))
                .lock_for_update()
                .first()
                .await?;
            let Some(share) = share else {
                return Ok(None);
            };

            let points = share.amount / Self::CENTS_PER_POINT;
            let returned = PointEntry::give_back(user_id, story.writer_id, points, share.goal_id).await?;

            share.delete().await?;

            Ok(Some(returned))
        })
        .await?;

        if let Some(returned) = returned {
            PointsReturned { entry_id: returned.id }.dispatch().await?;
        }

        Ok(())
    }
}

impl Contribution {
    /// Writes down a contribution from a checkout that Stripe reports as paid, with its payment,
    /// and counts it for the goals of the story.
    /// Does nothing for a checkout that is not a paid contribution, and nothing the second time.
    pub async fn record(checkout: &CheckoutSession) -> laravel::Result<()> {
        let details = &checkout.metadata;
        let id = |text: &Option<String>| text.as_deref().and_then(|text| text.parse::<u64>().ok());

        if checkout.mode != "payment"
            || details.purpose.as_deref() != Some("contribution")
            || checkout.payment_status.as_deref() != Some("paid")
        {
            return Ok(());
        }
        let (Some(story_id), Some(amount), Some(currency)) =
            (id(&details.story_id), checkout.amount_total, &checkout.currency)
        else {
            return Ok(());
        };
        let Some(story) = Story::find(story_id).await? else {
            return Ok(());
        };

        let giver = match id(&details.user_id) {
            Some(user_id) => User::find(user_id).await?,
            None => None,
        };
        // A reader gets the receipt at the address of their account. Stripe asked anyone else for one.
        let email = giver.as_ref().map(|giver| giver.email.clone()).or_else(|| {
            checkout
                .customer_details
                .as_ref()
                .and_then(|customer| customer.email.clone())
        });
        let Some(email) = email else {
            return Ok(());
        };

        let recorded = db::transaction(async |_| {
            story.hold_goals().await?;

            let contribution = Self::first_or_create(
                Self::stripe_checkout_session_id.eq(&checkout.id),
                create!(Contribution {
                    story_id: story.id,
                    user_id: giver.as_ref().map(|giver| giver.id),
                    name: details.name.clone(),
                    email: &email,
                    currency: currency,
                    waiting: amount,
                    ..
                }),
            )
            .found_or_created()
            .await?;

            let FoundOrCreated::Created(contribution) = contribution else {
                return Ok(None);
            };

            create!(Payment {
                user_id: contribution.user_id,
                writer_id: story.writer_id,
                contribution_id: Some(contribution.id),
                amount: amount,
                currency: currency,
                stripe_payment_intent_id: checkout.payment_intent.clone(),
                paid_at: laravel::now().timestamp(),
            })
            .await?;

            story.fill_goals().await?;

            Ok(Some(contribution.id))
        })
        .await?;

        if let Some(contribution_id) = recorded {
            ContributionReceived { contribution_id }.dispatch().await?;
        }

        Ok(())
    }
}

impl Contribution {
    /// Puts points of a reader into the goal of a story that collects. Gives nothing when no goal
    /// collects, when the reader has fewer points, or when the goal has less room than the points fill.
    pub async fn give_points(
        story: &Story,
        giver: &User,
        points: u32,
        name: Option<&str>,
    ) -> laravel::Result<Option<Self>> {
        db::transaction(async |_| {
            story.hold_goals().await?;

            let Some(goal) = story.collecting_goal().await? else {
                return Ok(None);
            };

            if points > goal.room_for_points().await?
                || !PointEntry::spend(giver.id, story.writer_id, points, &goal).await?
            {
                return Ok(None);
            }

            let contribution = create!(Contribution {
                story_id: story.id,
                user_id: Some(giver.id),
                name: name.map(str::to_string),
                email: &giver.email,
                currency: &goal.currency,
                waiting: points * Share::CENTS_PER_POINT,
                points: points,
                ..
            })
            .await?;

            story.fill_goals().await?;

            Ok(Some(contribution))
        })
        .await
    }
}

/// Money that readers gave to a story and that counts for no goal yet, in one currency.
#[derive(db::FromRow, Serialize)]
pub struct Waiting {
    pub amount: i64,
    pub currency: String,
}

impl Contribution {
    /// What waits for the next goal of a story.
    pub async fn waiting_for(story: &Story) -> laravel::Result<Vec<Waiting>> {
        db::table("contributions")
            .select(("currency", col("waiting").sum().alias("amount")))
            .filter(col("story_id").eq(story.id))
            .filter(col("waiting").gt(0))
            .group_by(["currency"])
            .order_by("currency")
            .get()
            .await
    }

    /// Stops counting for the goals, because the money went back.
    /// A goal that was funded with it stays funded.
    pub async fn take_back(&mut self) -> laravel::Result<()> {
        self.shares().delete().await?;

        update!(self { waiting: 0_u32 }).await
    }
}

/// The readers to thank for a goal.
#[derive(Default, Serialize)]
pub struct Credits {
    /// What the readers who want to be named are called, in the order they gave.
    pub names: Vec<String>,
    /// How many readers gave without a name.
    pub unnamed: usize,
}

/// A goal that readers brought together and whose chapter is not out yet.
#[derive(db::FromRow, Serialize)]
pub struct AwaitedGoal {
    pub title: String,
    pub description: Option<String>,
}

impl Goal {
    /// The readers who gave to this goal. Someone who gave more than once is there once.
    pub async fn credits(&self) -> laravel::Result<Credits> {
        let contributions = Contribution::query()
            .has_where(Contribution::shares, Share::goal_id.eq(self.id))
            .order_by(Contribution::id)
            .get()
            .await?;
        // A reader is known by their account, and anyone else by where their receipt went.
        let mut givers: Vec<(Option<u64>, String, Option<String>)> = Vec::new();

        for contribution in contributions {
            let email = contribution.email.to_lowercase();
            let known = givers
                .iter_mut()
                .find(|(user_id, address, _)| match contribution.user_id {
                    Some(id) => *user_id == Some(id),
                    None => user_id.is_none() && *address == email,
                });

            match known {
                Some((_, _, name)) => *name = name.take().or(contribution.name),
                None => givers.push((contribution.user_id, email, contribution.name)),
            }
        }

        let mut credits = Credits::default();

        for (_, _, name) in givers {
            match name {
                Some(name) => credits.names.push(name),
                None => credits.unnamed += 1,
            }
        }

        Ok(credits)
    }

    /// Whether readers gave to this goal. Its amount and its place in the queue then stay as they are.
    pub async fn has_money(&self) -> laravel::Result<bool> {
        let kept = self.funded_at.is_some() && self.cancelled_at.is_none();

        Ok(kept || self.shares().exists().await?)
    }

    /// Whether the writer can cancel this goal: readers gave to it and did not get its chapter yet.
    pub async fn can_be_cancelled(&self) -> laravel::Result<bool> {
        if self.cancelled_at.is_some() || !self.has_money().await? {
            return Ok(false);
        }

        Ok(!self.chapter().filter(Chapter::is_out()).exists().await?)
    }

    /// Stops the goal for good and gives back what readers gave for it, share by share on the queue.
    /// Doing it again for a cancelled goal tries the shares that are still there once more.
    pub async fn cancel(&mut self) -> laravel::Result<()> {
        let story = self.story().first_or_fail().await?;

        db::transaction(async |_| {
            story.hold_goals().await?;

            if self.cancelled_at.is_none() {
                update!(self {
                    cancelled_at: Some(laravel::now().timestamp()),
                    chapter_id: None::<u64>,
                })
                .await?;
            }

            for share in self.shares().get().await? {
                RefundShare { share_id: share.id }.dispatch().await?;
            }

            Ok(())
        })
        .await
    }

    /// How many points still fit in this goal. A point fills 1.00, so less than that takes none.
    pub async fn room_for_points(&self) -> laravel::Result<u32> {
        Ok(self.target.saturating_sub(self.collected().await?) / Share::CENTS_PER_POINT)
    }

    /// The part of what readers brought together that came as points, in cents. It brings the writer no money.
    pub async fn collected_in_points(&self) -> laravel::Result<u32> {
        let points: Option<i64> = self
            .shares()
            .has_where(Share::contribution, Contribution::points.gt(0))
            .sum(Share::amount)
            .await?;

        Ok(points.and_then(|points| u32::try_from(points).ok()).unwrap_or_default())
    }

    /// How many of the contributions that count for this goal were made with points.
    pub async fn contributions_with_points(&self) -> laravel::Result<u64> {
        self.shares()
            .has_where(Share::contribution, Contribution::points.gt(0))
            .count()
            .await
    }

    /// What readers brought together for this goal so far, in cents.
    pub async fn collected(&self) -> laravel::Result<u32> {
        let collected: Option<i64> = self.shares().sum(Share::amount).await?;

        Ok(collected
            .and_then(|collected| u32::try_from(collected).ok())
            .unwrap_or_default())
    }
}

impl Story {
    /// Whether someone gave for the goals of this story.
    pub async fn has_contributions(&self) -> laravel::Result<bool> {
        Contribution::query()
            .filter(Contribution::story_id.eq(self.id))
            .exists()
            .await
    }

    /// The goal that collects: the first one in the queue that readers have not brought together yet.
    pub async fn collecting_goal(&self) -> laravel::Result<Option<Goal>> {
        self.goals()
            .filter(Goal::funded_at.is_null())
            .filter(Goal::cancelled_at.is_null())
            .order_by(Goal::position)
            .first()
            .await
    }

    /// The goals readers brought together that still wait for their chapter: the writer has not said
    /// which chapter it is, or readers cannot open that chapter yet.
    pub async fn awaited_goals(&self) -> laravel::Result<Vec<AwaitedGoal>> {
        db::table("goals")
            .left_join("chapters", col("chapters.id").eq(col("goals.chapter_id")))
            .select(["goals.title", "goals.description"])
            .filter(col("goals.story_id").eq(self.id))
            .filter(col("goals.funded_at").is_not_null())
            .filter(col("goals.cancelled_at").is_null())
            .filter(
                col("chapters.published_at").is_null() | col("chapters.published_at").gt(laravel::now().timestamp()),
            )
            .order_by("goals.position")
            .get()
            .await
    }

    /// Counts the money that waits for the goals that still collect, in the order of the queue.
    /// A goal that gets its whole amount is funded, and what is left over goes on to the next one.
    pub async fn fill_goals(&self) -> laravel::Result<()> {
        db::transaction(async |_| {
            self.hold_goals().await?;

            let goals = self
                .goals()
                .filter(Goal::funded_at.is_null())
                .filter(Goal::cancelled_at.is_null())
                .order_by(Goal::position)
                .get()
                .await?;
            let mut waiting = Contribution::query()
                .filter(Contribution::story_id.eq(self.id))
                .filter(Contribution::waiting.gt(0))
                .order_by(Contribution::id)
                .get()
                .await?;

            for mut goal in goals {
                let mut room = goal.target.saturating_sub(goal.collected().await?);

                for contribution in &mut waiting {
                    let part = contribution.waiting.min(room);

                    if part == 0 || contribution.currency != goal.currency {
                        continue;
                    }

                    create!(Share {
                        contribution_id: contribution.id,
                        goal_id: goal.id,
                        amount: part,
                    })
                    .await?;
                    update!(contribution { waiting -= part }).await?;

                    room -= part;
                }

                // Only the first goal that is not full collects, so the ones behind it wait.
                if room > 0 {
                    break;
                }

                update!(goal {
                    funded_at: Some(laravel::now().timestamp())
                })
                .await?;
            }

            Ok(())
        })
        .await
    }

    /// Lets one request at a time count money for the goals of this story, until its transaction is over.
    /// Two payments that come in together would otherwise both fill the same room in a goal.
    async fn hold_goals(&self) -> laravel::Result<()> {
        Self::query()
            .filter(Self::id.eq(self.id))
            .lock_for_update()
            .first()
            .await?;

        Ok(())
    }
}

#[factory(Contribution)]
pub struct ContributionFactory;

impl ContributionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Contribution> {
        create!(Contribution {
            story: Story::factory(),
            name: Some(fake.name()),
            email: fake.email(),
            currency: "usd",
            waiting: 0_u32,
            stripe_checkout_session_id: Some(format!("cs_test_{}", fake.uuid())),
        })
    }
}
