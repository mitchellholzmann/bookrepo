use laravel::prelude::*;

use crate::models::{Payment, PaymentPolicy, User};
use crate::support::stripe;

/// Sends a reader on to the page Stripe keeps for a payment, where the receipt and the invoice can be downloaded.
pub async fn show(Authenticated(user): Authenticated<User>, payment: Payment) -> laravel::Result<Redirect> {
    user.authorize(PaymentPolicy::view, &payment).await?;

    let Some(invoice) = &payment.stripe_invoice_id else {
        return Err(laravel::abort(404));
    };
    // The address of that page stops working after a while, so Stripe is asked for it each time.
    let page = stripe::invoice(invoice)
        .await?
        .and_then(|invoice| invoice.hosted_invoice_url);

    match page {
        Some(url) => Ok(Redirect::to(url)),
        None => Err(laravel::abort(404)),
    }
}
