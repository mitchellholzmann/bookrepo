use laravel::config::Section;
use laravel::head::{self, Head};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde_json::json;

use crate::config::payments::Payments;
use crate::config::services::Stripe;
use crate::http::handlers::stories;
use crate::models::{Purchase, Story, User};
use crate::support::stripe::{self, CheckoutSession, NewPurchase};

#[laravel::query]
pub struct Return {
    pub session_id: String,
}

/// The page where a reader pays once for a whole story. Stripe shows its form inside it.
pub async fn create(
    Authenticated(user): Authenticated<User>,
    config: Section<Stripe>,
    payments: Section<Payments>,
    story: Story,
) -> laravel::Result<Response> {
    let (Some(key), Some(price)) = (config.key().filter(|_| config.is_set()), story.price_of_story()) else {
        return Err(laravel::abort(404));
    };
    laravel::abort_if(story.chapters_out().await?.is_empty(), 404)?;

    if Purchase::of(&user, &story).await?.story {
        let status = format!("You already bought {}.", story.title);

        return Ok(redirect!(stories::show, &story).with("status", status).into_response());
    }

    let currency = payments.currency();
    // Stripe puts the id of the checkout in the place of the text between the braces.
    let return_url = format!("{}?session_id={{CHECKOUT_SESSION_ID}}", route!(show, &story)?);
    let checkout = stripe::start_purchase_checkout(&NewPurchase {
        buyer: &user,
        story: &story,
        chapter: None,
        book: None,
        amount: price,
        currency: &currency,
        return_url: &return_url,
    })
    .await?;

    head::merge(Head::new().title(format!("Buy {}", story.title)));

    Ok(inertia::render(
        "stories/purchase/Create",
        props! {
            story => json!({ "title": story.title, "slug": story.slug }),
            price,
            currency,
            stripe_key => key,
            client_secret => checkout.client_secret,
        },
    )
    .into_response())
}

/// Where Stripe sends a reader back to after paying for a story.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    story: Story,
    Query(query): Query<Return>,
) -> laravel::Result<Redirect> {
    let Some(checkout) = stripe::checkout_session(&query.session_id).await? else {
        return Err(laravel::abort(404));
    };
    laravel::abort_unless(Purchase::is_checkout_of(&checkout, &user, &story, None), 404)?;

    if checkout.status != "complete" {
        return Ok(redirect!(create, &story));
    }

    // Stripe reports the payment too, but that can arrive after the reader is back.
    Purchase::record(&checkout).await?;

    let status = if is_paid(&checkout) {
        format!(
            "Thank you! {} is yours. Every chapter opens to you as soon as it is out.",
            story.title
        )
    } else {
        format!(
            "Thank you! Your payment is on its way. {} opens to you when the bank has paid it, which can take a few days.",
            story.title
        )
    };

    Ok(redirect!(stories::show, &story).with("status", status))
}

pub fn is_paid(checkout: &CheckoutSession) -> bool {
    checkout.payment_status.as_deref() == Some("paid")
}
