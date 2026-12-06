use laravel::queue::{Queueable, job};
use spatie_laravel_stripe_webhooks::webhook_client::WebhookCall;

use crate::models::{Contribution, Donation, Purchase};
use crate::support::stripe::CheckoutSession;

/// Stripe reports that a checkout is finished, or that the money of one has come in.
#[derive(Queueable)]
pub struct RecordPaidCheckout {
    pub webhook_call: WebhookCall,
}

#[job]
impl RecordPaidCheckout {
    async fn handle(self) -> laravel::Result<()> {
        let checkout = &self.webhook_call.payload["data"]["object"];

        // The checkouts of memberships and payment methods are handled where the reader comes back to the site.
        if checkout["mode"] != "payment" {
            return Ok(());
        }

        let checkout: CheckoutSession = serde_json::from_value(checkout.clone())?;

        // Each of these leaves a checkout alone that is not its own.
        Contribution::record(&checkout).await?;
        Donation::record(&checkout).await?;
        Purchase::record(&checkout).await
    }
}
