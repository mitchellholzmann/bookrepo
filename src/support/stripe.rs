//! The parts of Stripe's answers this site reads.

use serde::Deserialize;

#[derive(Deserialize)]
pub struct Subscription {
    pub id: String,
    pub status: String,
    pub cancel_at_period_end: bool,
    pub ended_at: Option<i64>,
    #[serde(default)]
    pub metadata: Metadata,
    pub items: Items,
}

/// What this site wrote on a subscription when the reader started it.
#[derive(Default, Deserialize)]
pub struct Metadata {
    pub user_id: Option<String>,
    pub tier_id: Option<String>,
}

#[derive(Deserialize)]
pub struct Items {
    pub data: Vec<Item>,
}

#[derive(Deserialize)]
pub struct Item {
    pub current_period_start: i64,
    pub current_period_end: i64,
    pub price: Price,
}

#[derive(Deserialize)]
pub struct Price {
    pub unit_amount: u32,
    pub currency: String,
}
