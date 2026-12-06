use serde_json::{Value, json};

use crate::config::services::Stripe;
use crate::models::{MembershipState, Tier, User};

pub mod membership;

/// The tier a reader can pay for to open what is kept for a level: the lowest one from that level up
/// that has a price. A reader who already pays this writer changes their membership instead of
/// starting a second one. Nothing while the site takes no payments.
pub async fn offer(
    stripe: &Stripe,
    reader: Option<&User>,
    writer_id: u64,
    level: i32,
) -> laravel::Result<Option<Value>> {
    if !stripe.is_set() {
        return Ok(None);
    }
    let Some(tier) = Tier::for_sale_from(writer_id, level).await? else {
        return Ok(None);
    };
    let membership = match reader {
        Some(reader) => reader.membership_with(writer_id).await?,
        None => None,
    };

    Ok(Some(json!({
        "id": tier.id,
        "name": tier.name,
        "price": tier.price,
        "currency": tier.currency,
        "membership": membership.map(|membership| json!({
            "id": membership.id,
            // A membership that is stopped or behind on a payment first has to run again.
            "can_change": membership.state() == MembershipState::Running,
        })),
    })))
}
