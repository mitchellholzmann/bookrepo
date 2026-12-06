use laravel::queue::{Queueable, job};
use spatie_laravel_stripe_webhooks::webhook_client::WebhookCall;

use crate::models::Membership;
use crate::support::stripe::Subscription;

/// Stripe reports that a subscription started, changed or ended.
#[derive(Queueable)]
pub struct SyncMembership {
    pub webhook_call: WebhookCall,
}

#[job]
impl SyncMembership {
    async fn handle(self) -> laravel::Result<()> {
        let subscription: Subscription = serde_json::from_value(self.webhook_call.payload["data"]["object"].clone())?;

        Membership::sync(&subscription).await?;

        Ok(())
    }
}
