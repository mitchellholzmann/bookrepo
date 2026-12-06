use laravel::queue::{Queueable, job};

use crate::models::Share;

/// Gives back the part of a contribution that counted for a goal the writer cancelled.
#[derive(Queueable)]
pub struct RefundShare {
    pub share_id: u64,
}

#[job(tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl RefundShare {
    async fn handle(self) -> laravel::Result<()> {
        // The share is gone once its money went back.
        match Share::find(self.share_id).await? {
            Some(share) => share.give_back().await,
            None => Ok(()),
        }
    }
}
