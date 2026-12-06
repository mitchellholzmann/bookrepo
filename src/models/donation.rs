use laravel::db::{self, Builder, col};
use laravel::model::{BelongsTo, Faker, FoundOrCreated, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::events::DonationReceived;
use crate::models::payment::refunded;
use crate::models::{Payment, User, Writer};
use crate::support::stripe::CheckoutSession;

/// Money that someone gave a writer once, with the message they left for the writer.
/// What was paid is kept as the payment of the donation.
#[model]
pub struct Donation {
    pub id: u64,
    pub writer_id: u64,
    /// Empty for someone who was not logged in.
    pub user_id: Option<u64>,
    /// What the giver is called: the name on their account, or what a guest filled in.
    pub name: Option<String>,
    /// Where the receipt goes.
    pub email: String,
    /// Only the writer reads this.
    pub message: Option<String>,
    pub stripe_checkout_session_id: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub writer: BelongsTo<Writer>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}

impl Donation {
    /// Writes down a donation from a checkout that Stripe reports as paid, with its payment.
    /// Does nothing for a checkout that is not a paid donation, and nothing the second time.
    pub async fn record(checkout: &CheckoutSession) -> laravel::Result<()> {
        let details = &checkout.metadata;
        let id = |text: &Option<String>| text.as_deref().and_then(|text| text.parse::<u64>().ok());

        if checkout.mode != "payment"
            || details.purpose.as_deref() != Some("donation")
            || checkout.payment_status.as_deref() != Some("paid")
        {
            return Ok(());
        }
        let (Some(writer_id), Some(amount), Some(currency)) =
            (id(&details.writer_id), checkout.amount_total, &checkout.currency)
        else {
            return Ok(());
        };
        if !Writer::query().filter(Writer::id.eq(writer_id)).exists().await? {
            return Ok(());
        }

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

        let donation = Self::first_or_create(
            Self::stripe_checkout_session_id.eq(&checkout.id),
            create!(Donation {
                writer_id: writer_id,
                user_id: giver.as_ref().map(|giver| giver.id),
                name: details.name.clone(),
                email: email,
                message: details.message.clone(),
                ..
            }),
        )
        .await?;

        let payment = Payment::first_or_create(
            Payment::donation_id.eq(donation.id),
            create!(Payment {
                user_id: donation.user_id,
                writer_id: writer_id,
                amount: amount,
                currency: currency,
                stripe_payment_intent_id: checkout.payment_intent.clone(),
                paid_at: laravel::now().timestamp(),
                ..
            }),
        )
        .found_or_created()
        .await?;

        if let FoundOrCreated::Created(_) = payment {
            DonationReceived {
                donation_id: donation.id,
            }
            .dispatch()
            .await?;
        }

        Ok(())
    }
}

/// A donation as a line in the list a writer sees.
#[derive(db::FromRow, Serialize)]
pub struct DonationLine {
    pub id: u64,
    pub name: Option<String>,
    pub message: Option<String>,
    pub amount: u32,
    pub currency: String,
    pub paid_at: Timestamp,
    /// How much of the donation went back, when any of it did.
    pub refunded: Option<i64>,
    /// When the last of that went back.
    pub refunded_at: Option<Timestamp>,
}

impl DonationLine {
    /// The donations a writer received, newest first.
    pub fn of(writer: &Writer) -> Builder {
        db::table("donations")
            .join("payments", col("payments.donation_id").eq(col("donations.id")))
            .left_join(
                db::sub(refunded(), "refunded"),
                col("refunded.payment_id").eq(col("payments.id")),
            )
            .select([
                "donations.id",
                "donations.name",
                "donations.message",
                "payments.amount",
                "payments.currency",
                "payments.paid_at",
                "refunded.refunded",
                "refunded.refunded_at",
            ])
            .filter(col("donations.writer_id").eq(writer.id))
            .order_by(col("payments.paid_at").desc())
            .order_by(col("donations.id").desc())
    }
}

#[factory(Donation)]
pub struct DonationFactory;

impl DonationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Donation> {
        create!(Donation {
            writer: Writer::factory(),
            name: Some(fake.name()),
            email: fake.email(),
            stripe_checkout_session_id: format!("cs_test_{}", fake.uuid()),
        })
    }
}
