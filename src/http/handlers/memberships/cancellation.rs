use laravel::prelude::*;

use crate::http::handlers::support;
use crate::models::{Membership, MembershipPolicy, User};
use crate::support::stripe;

/// The reader stops. The membership ends when the month they paid for is over.
pub async fn store(Authenticated(user): Authenticated<User>, membership: Membership) -> laravel::Result<Redirect> {
    user.authorize(MembershipPolicy::update, &membership).await?;
    laravel::abort_unless(membership.runs(), 404)?;

    let (writer, tier) = stop_at_period_end(&membership, true).await?;
    let status = format!(
        "Your membership of {writer} is stopped. You keep the tier {tier} until the time you paid for is over."
    );

    Ok(redirect!(support::index).with("status", status))
}

/// The reader changes their mind before the membership has ended.
pub async fn destroy(Authenticated(user): Authenticated<User>, membership: Membership) -> laravel::Result<Redirect> {
    user.authorize(MembershipPolicy::update, &membership).await?;
    laravel::abort_unless(membership.runs(), 404)?;

    let (writer, _) = stop_at_period_end(&membership, false).await?;

    Ok(redirect!(support::index).with("status", format!("Your membership of {writer} goes on.")))
}

/// Tells Stripe, takes over its answer, and gives back the names of the writer and the tier.
async fn stop_at_period_end(membership: &Membership, stop: bool) -> laravel::Result<(String, String)> {
    let subscription = stripe::stop_at_period_end(&membership.stripe_subscription_id, stop).await?;
    Membership::sync(&subscription).await?;

    let tier = membership.tier().first_or_fail().await?;
    let writer = tier.writer().first_or_fail().await?;

    Ok((writer.pen_name, tier.name))
}
