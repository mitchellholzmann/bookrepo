use laravel::mail;
use laravel::queue::{Queueable, job};
use spatie_laravel_stripe_webhooks::webhook_client::WebhookCall;

use crate::jobs::EarnPoints;
use crate::mail::PaymentReceipt;
use crate::models::Payment;
use crate::support::stripe::Invoice;

/// Stripe reports that an invoice is paid. The first time, the reader gets a receipt by email
/// and the points of their tier.
#[derive(Queueable)]
pub struct RecordPayment {
    pub webhook_call: WebhookCall,
}

#[job]
impl RecordPayment {
    async fn handle(self) -> laravel::Result<()> {
        let invoice: Invoice = serde_json::from_value(self.webhook_call.payload["data"]["object"].clone())?;

        if let Some(payment) = Payment::record(&invoice).await? {
            let reader = payment.user().first_or_fail().await?;

            mail::to(&reader).queue(PaymentReceipt::new(&payment).await?).await?;
            EarnPoints { payment_id: payment.id }.dispatch().await?;
        }

        Ok(())
    }
}
