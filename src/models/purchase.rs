use std::collections::{HashMap, HashSet};

use laravel::model::{BelongsTo, Faker, FoundOrCreated, IntoCreate, create, factory, model, update};
use laravel::time::Timestamp;

use crate::events::PurchasePaid;
use crate::models::{Chapter, Payment, Story, User};
use crate::support::stripe::CheckoutSession;

/// A chapter or a whole story that a reader paid for once and reads for good.
/// What was paid is kept as the payment of the purchase.
#[model]
pub struct Purchase {
    pub id: u64,
    pub user_id: u64,
    pub story_id: u64,
    /// Empty when the whole story was bought.
    pub chapter_id: Option<u64>,
    pub stripe_checkout_session_id: String,
    /// Set when the money went back. The buyer then no longer has what they bought.
    pub refunded_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub story: BelongsTo<Story>,
    #[belongs_to]
    pub chapter: BelongsTo<Option<Chapter>>,
}

impl Purchase {
    /// What a reader bought of a story.
    pub async fn of(reader: &User, story: &Story) -> laravel::Result<Bought> {
        let mut bought = Self::of_readers([reader.id], story).await?;

        Ok(bought.remove(&reader.id).unwrap_or_default())
    }

    /// What each of these readers bought of a story. A reader who bought nothing is left out.
    pub async fn of_readers(
        readers: impl IntoIterator<Item = u64>,
        story: &Story,
    ) -> laravel::Result<HashMap<u64, Bought>> {
        let purchases = Self::query()
            .filter(Self::story_id.eq(story.id))
            .filter(Self::user_id.is_in(readers))
            .filter(Self::refunded_at.is_null())
            .get()
            .await?;
        let mut bought: HashMap<u64, Bought> = HashMap::new();

        for purchase in purchases {
            let bought = bought.entry(purchase.user_id).or_default();

            match purchase.chapter_id {
                Some(chapter_id) => {
                    bought.chapters.insert(chapter_id);
                }
                None => bought.story = true,
            }
        }

        Ok(bought)
    }
}

impl Purchase {
    /// Takes what was bought back from its buyer, because the money went back.
    pub async fn take_back(&mut self) -> laravel::Result<()> {
        if self.refunded_at.is_none() {
            update!(self {
                refunded_at: Some(laravel::now().timestamp())
            })
            .await?;
        }

        Ok(())
    }

    /// Whether a checkout at Stripe is the one of this reader for this story, or for this chapter of it.
    pub fn is_checkout_of(checkout: &CheckoutSession, reader: &User, story: &Story, chapter: Option<&Chapter>) -> bool {
        let details = &checkout.metadata;

        checkout.mode == "payment"
            && details.purpose.as_deref() == Some("purchase")
            && details.user_id == Some(reader.id.to_string())
            && details.story_id == Some(story.id.to_string())
            && details.chapter_id == chapter.map(|chapter| chapter.id.to_string())
    }

    /// Writes down a purchase from a checkout that Stripe reports as paid, with its payment.
    /// Does nothing for a checkout that is not a paid purchase, and nothing the second time.
    pub async fn record(checkout: &CheckoutSession) -> laravel::Result<()> {
        let details = &checkout.metadata;
        let id = |text: &Option<String>| text.as_deref().and_then(|text| text.parse::<u64>().ok());

        if checkout.mode != "payment"
            || details.purpose.as_deref() != Some("purchase")
            || checkout.payment_status.as_deref() != Some("paid")
        {
            return Ok(());
        }
        let (Some(user_id), Some(story_id), Some(amount), Some(currency)) = (
            id(&details.user_id),
            id(&details.story_id),
            checkout.amount_total,
            &checkout.currency,
        ) else {
            return Ok(());
        };
        let (Some(buyer), Some(story)) = (User::find(user_id).await?, Story::find(story_id).await?) else {
            return Ok(());
        };
        let chapter_id = match &details.chapter_id {
            None => None,
            Some(_) => {
                let chapter = match id(&details.chapter_id) {
                    Some(chapter_id) => story.chapters().find(chapter_id).await?,
                    None => None,
                };
                let Some(chapter) = chapter else {
                    return Ok(());
                };

                Some(chapter.id)
            }
        };

        let purchase = Self::first_or_create(
            Self::stripe_checkout_session_id.eq(&checkout.id),
            create!(Purchase {
                user_id: buyer.id,
                story_id: story.id,
                chapter_id: chapter_id,
                ..
            }),
        )
        .await?;

        let payment = Payment::first_or_create(
            Payment::purchase_id.eq(purchase.id),
            create!(Payment {
                user_id: Some(buyer.id),
                writer_id: story.writer_id,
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
            PurchasePaid {
                purchase_id: purchase.id,
            }
            .dispatch()
            .await?;
        }

        Ok(())
    }
}

impl Story {
    /// Whether a reader bought this story or one of its chapters.
    pub async fn is_bought(&self) -> laravel::Result<bool> {
        Purchase::query().filter(Purchase::story_id.eq(self.id)).exists().await
    }
}

impl Chapter {
    /// Whether a reader bought this chapter by itself.
    pub async fn is_bought(&self) -> laravel::Result<bool> {
        Purchase::query()
            .filter(Purchase::chapter_id.eq(self.id))
            .exists()
            .await
    }
}

/// What a reader bought of one story: all of it, or some of its chapters.
#[derive(Default)]
pub struct Bought {
    pub story: bool,
    pub chapters: HashSet<u64>,
}

impl Bought {
    pub fn covers(&self, chapter_id: u64) -> bool {
        self.story || self.chapters.contains(&chapter_id)
    }
}

#[factory(Purchase)]
pub struct PurchaseFactory;

impl PurchaseFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Purchase> {
        create!(Purchase {
            user: User::factory(),
            story: Story::factory(),
            stripe_checkout_session_id: format!("cs_test_{}", fake.uuid()),
        })
    }
}
