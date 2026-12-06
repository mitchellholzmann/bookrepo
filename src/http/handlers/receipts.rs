use laravel::prelude::*;

use crate::models::Payment;

/// Sends someone on to the page Stripe keeps for a payment, where the receipt can be downloaded.
/// It is opened through the signed link in an email, so that a giver without an account gets there too.
pub async fn show(payment: Payment) -> laravel::Result<Redirect> {
    match payment.receipt_url().await? {
        Some(url) => Ok(Redirect::to(url)),
        None => Err(laravel::abort(404)),
    }
}
