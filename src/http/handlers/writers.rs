use laravel::auth::Auth;
use laravel::config::Section;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use serde_json::{Value, json};

use crate::config::payments::Payments;
use crate::config::services::Stripe;
use crate::http::handlers::stories;
use crate::models::{Tier, User, Writer};

pub mod donations;

pub async fn show(
    auth: Auth<User>,
    stripe: Section<Stripe>,
    payments: Section<Payments>,
    writer: Writer,
) -> laravel::Result<Page> {
    let reader = auth.user().await?;
    let (tier, member) = match &reader {
        Some(reader) => (
            reader.tier_with(writer.id).await?,
            reader.is_member_of(writer.id).await?,
        ),
        None => (None, false),
    };

    head::merge(Head::new().title(&writer.pen_name));

    Ok(inertia::render(
        "writers/Show",
        props! {
            writer => json!({
                "pen_name": writer.pen_name,
                "slug": writer.slug,
                "bio": writer.bio,
                "avatar_url": writer.avatar_url().await?,
            }),
            stories => stories::cards(&writer).await?,
            books => stories::books::cards_of(&writer, &stripe, &payments).await?,
            tiers => tiers_for_sale(&writer, &stripe).await?,
            tier => tier.map(|tier| tier.name),
            member,
            donations => stripe.is_set(),
        },
    ))
}

/// The tiers a reader can become a member of, from the lowest to the highest. None while the site takes no payments.
async fn tiers_for_sale(writer: &Writer, stripe: &Stripe) -> laravel::Result<Vec<Value>> {
    if !stripe.is_set() {
        return Ok(Vec::new());
    }

    let tiers = writer
        .tiers()
        .filter(Tier::price.is_not_null())
        .order_by(Tier::level)
        .get()
        .await?;

    Ok(tiers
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
        .collect())
}
