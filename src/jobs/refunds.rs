use laravel::queue::{Queueable, job};
use spatie_laravel_stripe_webhooks::webhook_client::WebhookCall;

use crate::models::Refund;
use crate::support::stripe;

/// Stripe reports a refund, or that something about one changed.
#[derive(Queueable)]
pub struct RecordRefund {
    pub webhook_call: WebhookCall,
}

#[job]
impl RecordRefund {
    async fn handle(self) -> laravel::Result<()> {
        let refund: stripe::Refund = serde_json::from_value(self.webhook_call.payload["data"]["object"].clone())?;

        Refund::record(&refund).await?;

        Ok(())
    }
}
