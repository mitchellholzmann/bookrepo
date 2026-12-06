use laravel::queue::{Queueable, job};
use spatie_laravel_stripe_webhooks::webhook_client::WebhookCall;

use crate::models::Payment;
use crate::support::stripe::Invoice;

/// Stripe reports that an invoice is paid.
#[derive(Queueable)]
pub struct RecordPayment {
    pub webhook_call: WebhookCall,
}

#[job]
impl RecordPayment {
    async fn handle(self) -> laravel::Result<()> {
        let invoice: Invoice = serde_json::from_value(self.webhook_call.payload["data"]["object"].clone())?;

        Payment::record(&invoice).await?;

        Ok(())
    }
}
