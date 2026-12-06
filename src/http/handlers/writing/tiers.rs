use laravel::config::Section;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::config::payments::Payments;
use crate::models::{Chapter, Membership, Post, Tier, TierPolicy, User};
use crate::support::money;
use crate::support::stripe;

#[laravel::input]
#[validate(authenticated)]
pub struct NewTier {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(max_length(500))]
    description: Option<String>,
    price: Option<String>,
    #[validate(max_value(9999))]
    points: Option<u32>,
}

#[laravel::input]
#[validate(authorize(TierPolicy::update, route("tier")))]
pub struct EditTier {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(max_length(500))]
    description: Option<String>,
    price: Option<String>,
    #[validate(max_value(9999))]
    points: Option<u32>,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let writer = user.writer().first_or_fail().await?;
    let tiers = writer.tiers().order_by(Tier::level).get().await?;

    head::merge(Head::new().title("Tiers"));

    Ok(inertia::render(
        "writing/tiers/Index",
        props! {
            tiers => tiers
                .iter()
                .map(|tier| {
                    json!({
                        "id": tier.id,
                        "name": tier.name,
                        "description": tier.description,
                        "price": tier.price,
                        "currency": tier.currency,
                        "points": tier.points,
                    })
                })
                .collect::<Vec<_>>(),
        },
    ))
}

pub async fn create(payments: Section<Payments>) -> Page {
    head::merge(Head::new().title("New tier"));

    inertia::render("writing/tiers/Create", props! { currency => payments.currency() })
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    payments: Section<Payments>,
    Valid(form): Valid<NewTier>,
) -> laravel::Result<Redirect> {
    let writer = user.writer().first_or_fail().await?;
    let price = price(form.price.as_deref())?;

    create!(writer.tiers() {
        name: form.name,
        description: form.description,
        level: writer.next_tier_level().await?,
        price: price,
        currency: price.map(|_| payments.currency()),
        points: form.points.unwrap_or_default(),
    })
    .await?;

    Ok(redirect!(index).with("status", "Your tier is added."))
}

pub async fn edit(
    Authenticated(user): Authenticated<User>,
    payments: Section<Payments>,
    tier: Tier,
) -> laravel::Result<Page> {
    user.authorize(TierPolicy::update, &tier).await?;

    head::merge(Head::new().title(&tier.name));

    Ok(inertia::render(
        "writing/tiers/Edit",
        props! {
            tier => json!({
                "id": tier.id,
                "name": tier.name,
                "description": tier.description,
                "price": tier.price,
                "points": tier.points,
            }),
            currency => payments.currency(),
            in_use => in_use(&tier).await?,
        },
    ))
}

pub async fn update(
    payments: Section<Payments>,
    mut tier: Tier,
    Valid(form): Valid<EditTier>,
) -> laravel::Result<Redirect> {
    let price = price(form.price.as_deref())?;

    if let Some(product) = tier.stripe_product_id.as_deref().filter(|_| tier.name != form.name) {
        stripe::rename_product(product, &form.name).await?;
    }

    update!(tier {
        name: form.name,
        description: form.description,
        price: price,
        currency: price.map(|_| payments.currency()),
        points: form.points.unwrap_or_default(),
    })
    .await?;

    Ok(redirect!(index).with("status", "Your tier is saved."))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, tier: Tier) -> laravel::Result<Redirect> {
    user.authorize(TierPolicy::delete, &tier).await?;

    if in_use(&tier).await? {
        invalid!(tier => "This tier cannot be deleted. Chapters or posts are kept for it, or readers have paid for it.");
    }

    tier.delete().await?;

    Ok(redirect!(index).with("status", "Your tier is deleted."))
}

/// What a month costs in cents, from the amount a writer typed. Without an amount the tier has no price.
fn price(amount: Option<&str>) -> laravel::Result<Option<u32>> {
    let Some(amount) = amount else {
        return Ok(None);
    };
    let Some(cents) = money::price(amount) else {
        invalid!(price => "Give a price between 1.00 and 9,999.99, such as 5 or 7.50.");
    };

    Ok(Some(cents))
}

/// Whether something is kept for this tier, or a reader has paid for it.
/// Without the tier the first would open to everyone, and the second would lose its record.
async fn in_use(tier: &Tier) -> laravel::Result<bool> {
    let chapters = Chapter::query().filter(Chapter::minimum_tier_id.eq(tier.id));
    let posts = Post::query().filter(Post::minimum_tier_id.eq(tier.id));
    let memberships =
        Membership::query().filter(Membership::tier_id.eq(tier.id) | Membership::next_tier_id.eq(tier.id));

    Ok(chapters.exists().await? || posts.exists().await? || memberships.exists().await?)
}

/// The tiers of a writer to pick from in a form, from the lowest to the highest.
pub async fn options(writer_id: u64) -> laravel::Result<Vec<Value>> {
    let tiers = Tier::query()
        .filter(Tier::writer_id.eq(writer_id))
        .order_by(Tier::level)
        .get()
        .await?;

    Ok(tiers
        .iter()
        .map(|tier| json!({ "id": tier.id, "name": tier.name }))
        .collect())
}
