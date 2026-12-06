use laravel::auth::Auth;
use laravel::config::Section;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Deserialize;
use serde_json::json;

use crate::config::payments::Payments;
use crate::config::services::Stripe;
use crate::http::handlers::writers;
use crate::models::{Donation, User, Writer};
use crate::support::money;
use crate::support::stripe::{self, NewDonation};

/// The amounts a giver can pick with one click, in cents.
const SUGGESTIONS: [u32; 3] = [500, 1000, 2500];

#[laravel::input]
#[validate(anyone)]
pub struct Give {
    #[validate(required)]
    amount: String,
    #[validate(max_length(100))]
    name: Option<String>,
    // Stripe keeps the message on the checkout until it is paid, and takes no more than this.
    #[validate(max_length(500))]
    message: Option<String>,
}

#[derive(Deserialize)]
pub struct Checkout {
    checkout: String,
}

/// The form where someone chooses what to give a writer. No account is needed.
pub async fn create(
    auth: Auth<User>,
    config: Section<Stripe>,
    payments: Section<Payments>,
    writer: Writer,
) -> laravel::Result<Page> {
    laravel::abort_unless(config.is_set(), 404)?;

    head::merge(Head::new().title(format!("Donate · {}", writer.pen_name)));

    Ok(inertia::render(
        "writers/donations/Create",
        props! {
            writer => json!({ "pen_name": writer.pen_name, "slug": writer.slug }),
            currency => payments.currency(),
            suggestions => SUGGESTIONS,
            guest => auth.user().await?.is_none(),
        },
    ))
}

/// Starts the payment at Stripe and sends the giver on to the page where they pay.
pub async fn store(
    auth: Auth<User>,
    config: Section<Stripe>,
    payments: Section<Payments>,
    writer: Writer,
    Valid(form): Valid<Give>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(config.is_set(), 404)?;

    let Some(amount) = money::cents(&form.amount).filter(|cents| Donation::AMOUNTS.contains(cents)) else {
        invalid!(amount => "Give an amount between 1.00 and 9,999.99, such as 5 or 7.50.");
    };

    let giver = auth.user().await?;
    let name = match &giver {
        Some(giver) => Some(giver.name.as_str()),
        None => filled(&form.name),
    };
    // Stripe puts the id of the checkout in the place of the text between the braces.
    let return_url =
        route!(show, &writer, "CHECKOUT_SESSION_ID")?.replace("CHECKOUT_SESSION_ID", "{CHECKOUT_SESSION_ID}");

    let checkout = stripe::start_donation_checkout(&NewDonation {
        writer: &writer,
        giver: giver.as_ref(),
        name,
        message: filled(&form.message),
        amount,
        currency: &payments.currency(),
        return_url: &return_url,
    })
    .await?;

    Ok(redirect!(show, &writer, &checkout.id))
}

/// The page where a donation is paid. Stripe shows its form inside it, and sends the giver back here afterwards.
pub async fn show(
    config: Section<Stripe>,
    writer: Writer,
    Params(params): Params<Checkout>,
) -> laravel::Result<Response> {
    let Some(key) = config.key().filter(|_| config.is_set()) else {
        return Err(laravel::abort(404));
    };
    let Some(checkout) = stripe::checkout_session(&params.checkout).await? else {
        return Err(laravel::abort(404));
    };
    let details = &checkout.metadata;
    let (Some(amount), Some(currency)) = (checkout.amount_total, &checkout.currency) else {
        return Err(laravel::abort(404));
    };
    laravel::abort_unless(
        checkout.mode == "payment"
            && details.purpose.as_deref() == Some("donation")
            && details.writer_id == Some(writer.id.to_string()),
        404,
    )?;

    match checkout.status.as_str() {
        "open" => {
            head::merge(Head::new().title(format!("Donate · {}", writer.pen_name)));

            Ok(inertia::render(
                "writers/donations/Show",
                props! {
                    writer => json!({ "pen_name": writer.pen_name, "slug": writer.slug }),
                    amount,
                    currency,
                    stripe_key => key,
                    client_secret => checkout.client_secret,
                },
            )
            .into_response())
        }
        "complete" => {
            // Stripe reports the payment too, but that can arrive after the giver is back.
            Donation::record(&checkout).await?;

            let amount = money::display(amount, currency);
            let status = if checkout.payment_status.as_deref() == Some("paid") {
                format!(
                    "Thank you! Your donation of {amount} to {} came through.",
                    writer.pen_name
                )
            } else {
                format!(
                    "Thank you! Your donation of {amount} to {} is on its way. It can take a few days before the bank has paid it.",
                    writer.pen_name
                )
            };

            Ok(redirect!(writers::show, &writer).with("status", status).into_response())
        }
        // The time to pay ran out.
        _ => Ok(redirect!(create, &writer).into_response()),
    }
}

/// What someone typed into a field they may leave empty.
fn filled(text: &Option<String>) -> Option<&str> {
    text.as_deref().map(str::trim).filter(|text| !text.is_empty())
}
