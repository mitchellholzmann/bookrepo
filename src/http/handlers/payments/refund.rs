use laravel::db::col;
use laravel::head::{self, Head};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::{admin, writing};
use crate::models::{Payment, PaymentPolicy, ReceivedLine, Refund, User, Writer};
use crate::support::stripe;

/// Asks whether a payment should really go back, and says what ends with it.
pub async fn create(Authenticated(user): Authenticated<User>, payment: Payment) -> laravel::Result<Response> {
    user.authorize(PaymentPolicy::refund, &payment).await?;

    let yours = is_for(&user, &payment).await?;

    if payment.refunded().await? >= payment.amount {
        return Ok(to_the_list(yours)
            .with("status", "That payment was refunded before.")
            .into_response());
    }

    let line: ReceivedLine = ReceivedLine::all()
        .filter(col("payments.id").eq(payment.id))
        .sole()
        .await?;
    let ends_membership = payment.membership_it_keeps_running().await?.is_some();

    head::merge(Head::new().title("Refund a payment"));

    Ok(inertia::render(
        "payments/refund/Create",
        props! { payment => line, ends_membership, yours },
    )
    .into_response())
}

/// Gives back all that is left of a payment.
pub async fn store(Authenticated(user): Authenticated<User>, payment: Payment) -> laravel::Result<Redirect> {
    user.authorize(PaymentPolicy::refund, &payment).await?;

    let list = to_the_list(is_for(&user, &payment).await?);

    if payment.refunded().await? >= payment.amount {
        return Ok(list.with("status", "That payment was refunded before."));
    }

    let Some(payment_intent) = payment.stripe_payment().await? else {
        invalid!(payment => "Stripe does not know this payment, so it cannot be refunded from here.");
    };

    match stripe::refund(&payment_intent, &user).await? {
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

    if payment.refunded().await? < payment.amount {
        invalid!(payment => "Stripe did not give this payment back. Look at the payment in Stripe to see why.");
    }

    Ok(list.with(
        "status",
        "The payment is refunded. Whoever paid it gets an email about it.",
    ))
}

async fn is_for(user: &User, payment: &Payment) -> laravel::Result<bool> {
    user.writer().filter(Writer::id.eq(payment.writer_id)).exists().await
}

/// A writer goes back to their own payments, and an admin who refunds for someone else to all of them.
fn to_the_list(yours: bool) -> Redirect {
    if yours {
        redirect!(writing::payments::index)
    } else {
        redirect!(admin::payments::index)
    }
}
