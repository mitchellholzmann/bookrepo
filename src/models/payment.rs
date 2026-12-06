use laravel::auth::policy;
use laravel::db::{self, Builder, Condition, col};
use laravel::model::{BelongsTo, Faker, FoundOrCreated, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::Serialize;
use spatie_permission::HasRoles;

use crate::models::{Contribution, Donation, Membership, Purchase, Role, User, Writer};
use crate::support::stripe::{self, Invoice};

/// Money that someone paid and that Stripe collected: for a month of a membership, as a donation,
/// for a chapter, a story or a book that was bought, or for the chapter goals of a story.
/// A payment is written once and never changed.
#[model]
pub struct Payment {
    pub id: u64,
    /// Empty for a donation or a contribution by someone who was not logged in.
    pub user_id: Option<u64>,
    /// The writer the money is for.
    pub writer_id: u64,
    pub membership_id: Option<u64>,
    pub donation_id: Option<u64>,
    pub purchase_id: Option<u64>,
    pub contribution_id: Option<u64>,
    pub amount: u32,
    pub currency: String,
    /// Stripe makes an invoice for a month of a membership.
    pub stripe_invoice_id: Option<String>,
    /// A donation has no invoice. Stripe knows its payment by this id.
    pub stripe_payment_intent_id: Option<String>,
    /// The number Stripe prints on the invoice and the receipt.
    pub number: Option<String>,
    pub paid_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[belongs_to]
    pub writer: BelongsTo<Writer>,
    #[belongs_to]
    pub membership: BelongsTo<Option<Membership>>,
    #[belongs_to]
    pub donation: BelongsTo<Option<Donation>>,
    #[belongs_to]
    pub purchase: BelongsTo<Option<Purchase>>,
    #[belongs_to]
    pub contribution: BelongsTo<Option<Contribution>>,
}

impl Payment {
    /// Writes down an invoice of a membership that Stripe reports as paid. Gives the payment back
    /// the first time only, and nothing for an invoice without money or one this site has no part in.
    pub async fn record(invoice: &Invoice) -> laravel::Result<Option<Self>> {
        let Some(subscription) = invoice.subscription() else {
            return Ok(None);
        };
        if invoice.amount_paid == 0 {
            return Ok(None);
        }
        let Some(membership) = Self::membership_of(subscription).await? else {
            return Ok(None);
        };

        let paid_at = match invoice.status_transitions.paid_at {
            Some(moment) => Timestamp::from_second(moment)?,
            None => laravel::now().timestamp(),
        };

        let payment = Self::first_or_create(
            Self::stripe_invoice_id.eq(&invoice.id),
            create!(Payment {
                user_id: Some(membership.user_id),
                writer_id: membership.tier.writer_id,
                membership_id: Some(membership.id),
                amount: invoice.amount_paid,
                currency: &invoice.currency,
                number: invoice.number.clone(),
                paid_at: paid_at,
                ..
            }),
        )
        .found_or_created()
        .await?;

        Ok(match payment {
            FoundOrCreated::Created(payment) => Some(payment),
            FoundOrCreated::Found(_) => None,
        })
    }

    /// The payment that Stripe knows by this id. A month of a membership is known here
    /// by its invoice, so Stripe is asked which invoice the payment was for.
    pub async fn known_at_stripe_as(payment_intent: &str) -> laravel::Result<Option<Self>> {
        let paid_once = Self::query()
            .filter(Self::stripe_payment_intent_id.eq(payment_intent))
            .first()
            .await?;

        if paid_once.is_some() {
            return Ok(paid_once);
        }
        let Some(invoice) = stripe::invoice_paid_with(payment_intent).await? else {
            return Ok(None);
        };

        Self::query().filter(Self::stripe_invoice_id.eq(invoice)).first().await
    }

    /// Stripe's id of this payment. A month of a membership is known here by its invoice,
    /// so Stripe is asked which payment paid that.
    pub async fn stripe_payment(&self) -> laravel::Result<Option<String>> {
        if self.stripe_payment_intent_id.is_some() {
            return Ok(self.stripe_payment_intent_id.clone());
        }

        match &self.stripe_invoice_id {
            Some(invoice) => stripe::payment_of_invoice(invoice).await,
            None => Ok(None),
        }
    }

    /// The membership that ends when this payment goes back: one that still runs and has no
    /// newer payment. A payment for an earlier month was for time that is over.
    pub async fn membership_it_keeps_running(&self) -> laravel::Result<Option<Membership>> {
        let Some(membership) = self.membership().first().await? else {
            return Ok(None);
        };
        let pays_this_month = membership.runs()
            && membership
                .newest_payment()
                .await?
                .is_some_and(|newest| newest.id == self.id);

        Ok(pays_this_month.then_some(membership))
    }

    /// How much of this payment went back.
    pub async fn refunded(&self) -> laravel::Result<u32> {
        let refunded: Option<i64> = db::table("refunds")
            .filter(col("payment_id").eq(self.id))
            .sum("amount")
            .await?;

        Ok(refunded
            .and_then(|refunded| u32::try_from(refunded).ok())
            .unwrap_or_default())
    }

    /// The address of the page Stripe keeps for this payment, with the receipt to download.
    /// It stops working after a while, so Stripe is asked for it each time.
    pub async fn receipt_url(&self) -> laravel::Result<Option<String>> {
        if let Some(invoice) = &self.stripe_invoice_id {
            return Ok(stripe::invoice(invoice)
                .await?
                .and_then(|invoice| invoice.hosted_invoice_url));
        }

        match &self.stripe_payment_intent_id {
            Some(payment_intent) => stripe::receipt_url(payment_intent).await,
            None => Ok(None),
        }
    }

    /// Stripe can report a payment before it reports the subscription the payment is for.
    /// The membership is then taken over from Stripe first.
    async fn membership_of(subscription: &str) -> laravel::Result<Option<Membership>> {
        let known = || {
            Membership::query()
                .filter(Membership::stripe_subscription_id.eq(subscription))
                .with(Membership::tier)
                .first()
        };

        if let Some(membership) = known().await? {
            return Ok(Some(membership));
        }

        Membership::sync(&stripe::subscription(subscription).await?).await?;

        known().await
    }
}

/// A payment as a line in the list a reader sees.
#[derive(db::FromRow, Serialize)]
pub struct PaymentLine {
    pub id: u64,
    /// Set when the payment is a donation.
    pub donation_id: Option<u64>,
    /// Set when the payment is for something that was bought.
    pub purchase_id: Option<u64>,
    /// Set when the payment is for the chapter goals of a story. A payment that is none of these is for a membership.
    pub contribution_id: Option<u64>,
    pub amount: u32,
    pub currency: String,
    pub paid_at: Timestamp,
    /// The pen name of the writer the money went to.
    pub writer: String,
    /// The title of the story that was bought, that the bought chapter or book is from, or that has the goals.
    pub story: Option<String>,
    /// The title of the chapter that was bought.
    pub chapter: Option<String>,
    /// The title of the book that was bought.
    pub book: Option<String>,
    /// How much of the payment went back, when any of it did.
    pub refunded: Option<i64>,
    /// When the last of that went back.
    pub refunded_at: Option<Timestamp>,
}

impl PaymentLine {
    /// The payments of a reader, newest first.
    pub fn of(user: &User) -> Builder {
        db::table("payments")
            .join("writers", col("writers.id").eq(col("payments.writer_id")))
            .left_join("purchases", col("purchases.id").eq(col("payments.purchase_id")))
            .left_join(
                "contributions",
                col("contributions.id").eq(col("payments.contribution_id")),
            )
            .left_join("stories", of_the_story())
            .left_join("chapters", col("chapters.id").eq(col("purchases.chapter_id")))
            .left_join("books", col("books.id").eq(col("purchases.book_id")))
            .left_join(
                db::sub(refunded(), "refunded"),
                col("refunded.payment_id").eq(col("payments.id")),
            )
            .select([
                "payments.id",
                "payments.donation_id",
                "payments.purchase_id",
                "payments.contribution_id",
                "payments.amount",
                "payments.currency",
                "payments.paid_at",
                "writers.pen_name as writer",
                "stories.title as story",
                "chapters.title as chapter",
                "books.title as book",
                "refunded.refunded",
                "refunded.refunded_at",
            ])
            .filter(col("payments.user_id").eq(user.id))
            .order_by(col("payments.paid_at").desc())
            .order_by(col("payments.id").desc())
    }
}

/// Joins the story a payment has to do with: the one that was bought from, or the one with the goals.
fn of_the_story() -> Condition {
    col("stories.id").eq(col("purchases.story_id")) | col("stories.id").eq(col("contributions.story_id"))
}

/// What went back of each payment, and when the last of it did.
pub(super) fn refunded() -> Builder {
    db::table("refunds")
        .select((
            "payment_id",
            col("amount").sum().alias("refunded"),
            col("refunded_at").max().alias("refunded_at"),
        ))
        .group_by(["payment_id"])
}

/// A payment as a line in the list of the writer it was for.
#[derive(db::FromRow, Serialize)]
pub struct ReceivedLine {
    pub id: u64,
    pub amount: u32,
    pub currency: String,
    pub paid_at: Timestamp,
    /// The pen name of the writer the money was for.
    pub writer: String,
    /// The name of the reader who paid for a membership or bought something.
    pub reader: Option<String>,
    /// Set when the payment is a donation.
    pub donation_id: Option<u64>,
    /// The name the giver of a donation left, when they left one.
    pub giver: Option<String>,
    /// Set when the payment is for something that was bought.
    pub purchase_id: Option<u64>,
    /// Set when the payment is for the chapter goals of a story. A payment that is none of these is for a membership.
    pub contribution_id: Option<u64>,
    /// The name of whoever gave for the goals, unless they did not want to be named.
    pub contributor: Option<String>,
    /// The tier the membership has now.
    pub tier: Option<String>,
    pub story: Option<String>,
    pub chapter: Option<String>,
    /// The title of the book that was bought.
    pub book: Option<String>,
    /// How much of the payment went back, when any of it did.
    pub refunded: Option<i64>,
    /// When the last of that went back.
    pub refunded_at: Option<Timestamp>,
}

impl ReceivedLine {
    /// Every payment, newest first.
    pub fn all() -> Builder {
        db::table("payments")
            .join("writers", col("writers.id").eq(col("payments.writer_id")))
            // A giver chooses the name the writer sees, so the name of their account is left out.
            .left_join(
                "users",
                col("users.id").eq(col("payments.user_id"))
                    & col("payments.donation_id").is_null()
                    & col("payments.contribution_id").is_null(),
            )
            .left_join("donations", col("donations.id").eq(col("payments.donation_id")))
            .left_join("memberships", col("memberships.id").eq(col("payments.membership_id")))
            .left_join("tiers", col("tiers.id").eq(col("memberships.tier_id")))
            .left_join("purchases", col("purchases.id").eq(col("payments.purchase_id")))
            .left_join(
                "contributions",
                col("contributions.id").eq(col("payments.contribution_id")),
            )
            .left_join("stories", of_the_story())
            .left_join("chapters", col("chapters.id").eq(col("purchases.chapter_id")))
            .left_join("books", col("books.id").eq(col("purchases.book_id")))
            .left_join(
                db::sub(refunded(), "refunded"),
                col("refunded.payment_id").eq(col("payments.id")),
            )
            .select([
                "payments.id",
                "payments.amount",
                "payments.currency",
                "payments.paid_at",
                "writers.pen_name as writer",
                "users.name as reader",
                "payments.donation_id",
                "donations.name as giver",
                "payments.purchase_id",
                "payments.contribution_id",
                "contributions.name as contributor",
                "tiers.name as tier",
                "stories.title as story",
                "chapters.title as chapter",
                "books.title as book",
                "refunded.refunded",
                "refunded.refunded_at",
            ])
            .order_by(col("payments.paid_at").desc())
            .order_by(col("payments.id").desc())
    }

    /// The payments that were for a writer, newest first.
    pub fn of(writer: &Writer) -> Builder {
        Self::all().filter(col("payments.writer_id").eq(writer.id))
    }
}

pub struct PaymentPolicy;

#[policy]
impl PaymentPolicy {
    pub async fn view(user: &User, payment: &Payment) -> laravel::Result<bool> {
        Ok(payment.user_id == Some(user.id))
    }

    /// An admin gives any payment back, and a writer the ones that were for them.
    pub async fn refund(user: &User, payment: &Payment) -> laravel::Result<bool> {
        if user.has_role(Role::Admin).await? {
            return Ok(true);
        }

        user.writer().filter(Writer::id.eq(payment.writer_id)).exists().await
    }
}

#[factory(Payment)]
pub struct PaymentFactory;

impl PaymentFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Payment> {
        create!(Payment {
            user: User::factory(),
            writer: Writer::factory(),
            membership: Membership::factory(),
            amount: 500_u32,
            currency: "usd",
            stripe_invoice_id: Some(format!("in_{}", fake.uuid())),
            paid_at: laravel::now().timestamp(),
        })
    }
}
