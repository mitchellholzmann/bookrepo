use laravel::config::Section;
use laravel::head::{self, Head};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde_json::json;

use crate::config::payments::Payments;
use crate::config::services::Stripe;
use crate::http::handlers::stories::books;
use crate::http::handlers::stories::purchase::{Return, is_paid};
use crate::models::{Book, Purchase, Story, User};
use crate::support::stripe::{self, NewPurchase};

/// The page where a reader pays once for a book. Stripe shows its form inside it.
pub async fn create(
    Authenticated(user): Authenticated<User>,
    config: Section<Stripe>,
    payments: Section<Payments>,
    story: Story,
    book: Book,
) -> laravel::Result<Response> {
    let Some(key) = config.key().filter(|_| config.is_set()) else {
        return Err(laravel::abort(404));
    };
    laravel::abort_unless(book.is_ready_to_sell().await?, 404)?;

    if books::gets_file(&user, &story, &book).await? {
        let status = format!("You can already download {}.", book.title);

        return Ok(redirect!(books::show, &story, &book)
            .with("status", status)
            .into_response());
    }

    let currency = payments.currency();
    // Stripe puts the id of the checkout in the place of the text between the braces.
    let return_url = format!("{}?session_id={{CHECKOUT_SESSION_ID}}", route!(show, &story, &book)?);
    let checkout = stripe::start_purchase_checkout(&NewPurchase {
        buyer: &user,
        story: &story,
        chapter: None,
        book: Some(&book),
        amount: book.price,
        currency: &currency,
        return_url: &return_url,
    })
    .await?;

    head::merge(Head::new().title(format!("Buy {}", book.title)));

    Ok(inertia::render(
        "stories/books/purchase/Create",
        props! {
            story => json!({ "title": story.title, "slug": story.slug }),
            book => json!({ "id": book.id, "title": book.title }),
            price => book.price,
            currency,
            stripe_key => key,
            client_secret => checkout.client_secret,
        },
    )
    .into_response())
}

/// Where Stripe sends a reader back to after paying for a book.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    story: Story,
    book: Book,
    Query(query): Query<Return>,
) -> laravel::Result<Redirect> {
    let Some(checkout) = stripe::checkout_session(&query.session_id).await? else {
        return Err(laravel::abort(404));
    };
    laravel::abort_unless(Purchase::is_checkout_of_book(&checkout, &user, &book), 404)?;

    if checkout.status != "complete" {
        return Ok(redirect!(create, &story, &book));
    }

    // Stripe reports the payment too, but that can arrive after the reader is back.
    Purchase::record(&checkout).await?;

    let status = if is_paid(&checkout) {
        format!(
            "Thank you! {} is yours. Download it here whenever you like.",
            book.title
        )
    } else {
        format!(
            "Thank you! Your payment is on its way. {} is yours when the bank has paid it, which can take a few days.",
            book.title
        )
    };

    Ok(redirect!(books::show, &story, &book).with("status", status))
}
