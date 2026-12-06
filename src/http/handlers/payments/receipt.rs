use laravel::prelude::*;

use crate::models::{Payment, PaymentPolicy, User};

/// Sends a reader on to the page Stripe keeps for a payment, where the receipt and the invoice can be downloaded.
pub async fn show(Authenticated(user): Authenticated<User>, payment: Payment) -> laravel::Result<Redirect> {
    user.authorize(PaymentPolicy::view, &payment).await?;

    match payment.receipt_url().await? {
        Some(url) => Ok(Redirect::to(url)),
        None => Err(laravel::abort(404)),
    }
}
