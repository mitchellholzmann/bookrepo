//! The calls this site makes to Stripe, and the parts of Stripe's answers it reads.

use laravel::http::client::{self, PendingRequest};
use laravel::prelude::*;
use serde::Deserialize;

use crate::config::services::Stripe;
use crate::models::{Tier, User};

/// The version of Stripe's API that these calls were written against.
const VERSION: &str = "2026-11-18.endive";

#[derive(Deserialize)]
struct Created {
    id: String,
}

#[derive(Deserialize)]
pub struct CheckoutSession {
    pub status: String,
    pub client_secret: Option<String>,
    pub customer: Option<String>,
    /// Only filled in by [`checkout_session`], which asks Stripe for the whole subscription.
    pub subscription: Option<Subscription>,
}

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

/// What this site wrote on a subscription: who started it and for which tier.
#[derive(Default, Deserialize)]
pub struct Metadata {
    pub user_id: Option<String>,
    pub tier_id: Option<String>,
    /// The lower tier the reader goes to, and the moment the paid month is over and they do.
    pub next_tier_id: Option<String>,
    pub next_tier_from: Option<String>,
    /// What the tier in `tier_id` costs the reader, while the subscription already holds the price of the next one.
    pub tier_price: Option<String>,
}

#[derive(Deserialize)]
pub struct Items {
    pub data: Vec<Item>,
}

#[derive(Deserialize)]
pub struct Item {
    pub id: String,
    pub current_period_start: i64,
    pub current_period_end: i64,
    pub price: Price,
}

#[derive(Deserialize)]
pub struct Price {
    pub unit_amount: u32,
    pub currency: String,
}

fn api() -> laravel::Result<PendingRequest> {
    let config = laravel::config();
    let Some(secret) = config.section::<Stripe>().secret() else {
        return Err(laravel::abort(503));
    };

    Ok(client::base_url("https://api.stripe.com/v1")
        .token(secret)
        .header("Stripe-Version", VERSION)
        .timeout(15.seconds()))
}

pub async fn create_customer(user: &User) -> laravel::Result<String> {
    let customer: Created = api()?
        .post("/customers")
        .form([
            ("email", user.email.clone()),
            ("name", user.name.clone()),
            ("metadata[user_id]", user.id.to_string()),
        ])
        .ensure_successful()
        .await?
        .json()?;

    Ok(customer.id)
}

/// A tier is one product at Stripe. What it costs is said again at every checkout.
pub async fn create_product(tier: &Tier) -> laravel::Result<String> {
    let product: Created = api()?
        .post("/products")
        .form([("name", tier.name.clone()), ("metadata[tier_id]", tier.id.to_string())])
        .ensure_successful()
        .await?
        .json()?;

    Ok(product.id)
}

pub async fn rename_product(product: &str, name: &str) -> laravel::Result<()> {
    api()?
        .post(format!("/products/{product}"))
        .form([("name", name)])
        .ensure_successful()
        .await?;

    Ok(())
}

/// Starts a checkout that is shown inside a page of the site, for a membership that is paid every month.
pub async fn start_membership_checkout(
    customer: &str,
    product: &str,
    user: &User,
    tier: &Tier,
    price: u32,
    currency: &str,
    return_url: &str,
) -> laravel::Result<CheckoutSession> {
    let session = api()?
        .post("/checkout/sessions")
        .form([
            ("mode", "subscription".to_string()),
            ("ui_mode", "embedded_page".to_string()),
            ("customer", customer.to_string()),
            ("return_url", return_url.to_string()),
            ("line_items[0][quantity]", "1".to_string()),
            ("line_items[0][price_data][product]", product.to_string()),
            ("line_items[0][price_data][currency]", currency.to_string()),
            ("line_items[0][price_data][unit_amount]", price.to_string()),
            ("line_items[0][price_data][recurring][interval]", "month".to_string()),
            ("subscription_data[metadata][user_id]", user.id.to_string()),
            ("subscription_data[metadata][tier_id]", tier.id.to_string()),
        ])
        .ensure_successful()
        .await?
        .json()?;

    Ok(session)
}

/// Lets a subscription end when the paid month is over, or lets it go on after all.
pub async fn stop_at_period_end(subscription: &str, stop: bool) -> laravel::Result<Subscription> {
    let subscription = api()?
        .post(format!("/subscriptions/{subscription}"))
        .form([("cancel_at_period_end", stop.to_string())])
        .ensure_successful()
        .await?
        .json()?;

    Ok(subscription)
}

/// The checkout with this id, with its subscription. Stripe does not know every id a visitor can make up.
pub async fn checkout_session(id: &str) -> laravel::Result<Option<CheckoutSession>> {
    let well_formed = id.starts_with("cs_")
        && id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_');

    if !well_formed {
        return Ok(None);
    }

    let response = api()?
        .get(format!("/checkout/sessions/{id}"))
        .query([("expand[]", "subscription")])
        .await?;

    if response.status() == 404 {
        return Ok(None);
    }

    Ok(Some(response.ensure_successful()?.json()?))
}
