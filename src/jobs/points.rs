use laravel::queue::{Queueable, job};

use crate::models::{Payment, PointEntry};

/// Gives a reader the points of their tier for a month they paid for.
#[derive(Queueable)]
pub struct EarnPoints {
    pub payment_id: u64,
}

#[job(tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl EarnPoints {
    async fn handle(self) -> laravel::Result<()> {
        if let Some(payment) = Payment::find(self.payment_id).await? {
            PointEntry::earn(&payment).await?;
        }

        Ok(())
    }
}
