use laravel::config::Section;
use laravel::head::{self, Head};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde_json::json;

use crate::config::payments::Payments;
use crate::config::services::Stripe;
use crate::http::handlers::stories::chapters;
use crate::http::handlers::stories::purchase::{Return, is_paid};
use crate::models::{Chapter, Purchase, Story, User};
use crate::support::stripe::{self, NewPurchase};

/// The page where a reader pays once for a chapter that is still closed to them. Stripe shows its form inside it.
pub async fn create(
    Authenticated(user): Authenticated<User>,
    config: Section<Stripe>,
    payments: Section<Payments>,
    story: Story,
    chapter: Chapter,
) -> laravel::Result<Response> {
    let (Some(key), Some(price)) = (config.key().filter(|_| config.is_set()), story.price_of_chapter()) else {
        return Err(laravel::abort(404));
    };
    let chapters = story.chapters_out().await?;
    let index = chapters.iter().position(|line| line.id == chapter.id).or_abort(404)?;

    match story.locks_for(Some(&user), &chapters).await?.swap_remove(index) {
        None => {
            return Ok(redirect!(chapters::show, &story, &chapter)
                .with("status", "You can already read this chapter.")
                .into_response());
        }
        Some(lock) => laravel::abort_unless(lock.is_for_sale(), 404)?,
    }

    let currency = payments.currency();
    // Stripe puts the id of the checkout in the place of the text between the braces.
    let return_url = format!("{}?session_id={{CHECKOUT_SESSION_ID}}", route!(show, &story, &chapter)?);
    let checkout = stripe::start_purchase_checkout(&NewPurchase {
        buyer: &user,
        story: &story,
        chapter: Some(&chapter),
        book: None,
        amount: price,
        currency: &currency,
        return_url: &return_url,
    })
    .await?;

    head::merge(Head::new().title(format!("Buy {} · {}", chapter.title, story.title)));

    Ok(inertia::render(
        "stories/chapters/purchase/Create",
        props! {
            story => json!({ "title": story.title, "slug": story.slug }),
            chapter => json!({ "id": chapter.id, "number": index + 1, "title": chapter.title }),
            price,
            currency,
            stripe_key => key,
            client_secret => checkout.client_secret,
        },
    )
    .into_response())
}

/// Where Stripe sends a reader back to after paying for a chapter.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    story: Story,
    chapter: Chapter,
    Query(query): Query<Return>,
) -> laravel::Result<Redirect> {
    let Some(checkout) = stripe::checkout_session(&query.session_id).await? else {
        return Err(laravel::abort(404));
    };
    laravel::abort_unless(Purchase::is_checkout_of(&checkout, &user, &story, Some(&chapter)), 404)?;

    if checkout.status != "complete" {
        return Ok(redirect!(create, &story, &chapter));
    }

    // Stripe reports the payment too, but that can arrive after the reader is back.
    Purchase::record(&checkout).await?;

    let status = if is_paid(&checkout) {
        "Thank you! This chapter is yours to read for good."
    } else {
        "Thank you! Your payment is on its way. The chapter opens to you when the bank has paid it, which can take a few days."
    };

    Ok(redirect!(chapters::show, &story, &chapter).with("status", status))
}
