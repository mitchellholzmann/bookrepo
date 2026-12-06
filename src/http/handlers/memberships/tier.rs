use laravel::config::Section;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;

use crate::config::services::Stripe;
use crate::http::handlers::support;
use crate::models::{Membership, MembershipPolicy, MembershipState, Tier, User};
use crate::support::stripe::{self, Offer, Subscription};

#[laravel::input]
#[validate(authorize(MembershipPolicy::update, route("membership")))]
pub struct ChangeTier {
    #[validate(required, label = "tier")]
    tier_id: u64,
}

/// The page where a member picks another tier of the same writer.
pub async fn edit(
    Authenticated(user): Authenticated<User>,
    config: Section<Stripe>,
    membership: Membership,
) -> laravel::Result<Page> {
    user.authorize(MembershipPolicy::update, &membership).await?;
    laravel::abort_unless(can_change(&config, &membership), 404)?;

    let current = membership.tier().first_or_fail().await?;
    let writer = current.writer().first_or_fail().await?;
    let tiers = choices(&membership, &current).await?;

    head::merge(Head::new().title(format!("Change tier · {}", writer.pen_name)));

    Ok(inertia::render(
        "memberships/tier/Edit",
        props! {
            membership => json!({ "id": membership.id, "renews_at": membership.renews_at }),
            writer => json!({ "pen_name": writer.pen_name, "slug": writer.slug }),
            tiers => tiers
                .iter()
                .map(|tier| {
                    json!({
                        "id": tier.id,
                        "name": tier.name,
                        "description": tier.description,
                        "price": tier.price,
                        "currency": membership.currency,
                        "points": tier.points,
                        "standing": standing(tier, &current, &membership),
                    })
                })
                .collect::<Vec<_>>(),
        },
    ))
}

/// Going up counts at once and starts a new paid month. Going down waits until the paid month is over.
pub async fn update(
    config: Section<Stripe>,
    membership: Membership,
    Valid(form): Valid<ChangeTier>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(can_change(&config, &membership), 404)?;
    choice(&membership, form.tier_id).await?;

    // Stripe can know more than its events have told this site, such as a paid month that just ended.
    let subscription = stripe::subscription(&membership.stripe_subscription_id).await?;
    let Some(membership) = Membership::sync(&subscription).await? else {
        return Err(laravel::abort(404));
    };
    laravel::abort_unless(can_change(&config, &membership), 404)?;

    let (current, mut chosen, standing) = choice(&membership, form.tier_id).await?;
    let writer = current.writer().first_or_fail().await?;
    let product = stripe::product_of(&mut chosen).await?;
    let price_now = price_now(&membership, &current, &subscription);
    let offer = Offer {
        tier_id: chosen.id,
        product: &product,
        price: chosen
            .price
            .filter(|_| standing != Standing::Current)
            .unwrap_or(price_now),
        currency: &membership.currency,
    };

    let (changed, status) = match standing {
        Standing::Higher => {
            let Some(changed) = stripe::raise_tier(&subscription, &offer).await? else {
                invalid!(tier_id => "The payment for this tier did not come through, so nothing has changed.");
            };
            let status = format!(
                "You now have the tier {} of {}. A new paid month started today.",
                chosen.name, writer.pen_name
            );

            (changed, status)
        }
        Standing::Lower => (
            stripe::lower_tier_later(&subscription, current.id, price_now, &offer).await?,
            format!(
                "Your membership of {} changes to the tier {} when the month you paid for is over. Until then you keep the tier {}.",
                writer.pen_name, chosen.name, current.name
            ),
        ),
        Standing::Current | Standing::Next => (
            stripe::keep_tier(&subscription, &offer).await?,
            format!("You keep the tier {} of {}.", chosen.name, writer.pen_name),
        ),
    };

    Membership::sync(&changed).await?;

    Ok(redirect!(support::index).with("status", status))
}

/// Where a tier stands for a member.
#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Standing {
    /// The tier they have.
    Current,
    /// The lower tier they go to when the paid month is over.
    Next,
    Higher,
    Lower,
}

/// A membership that is stopped or behind on a payment first has to run again.
fn can_change(config: &Stripe, membership: &Membership) -> bool {
    config.is_set() && membership.state() == MembershipState::Running
}

/// The tiers of the writer that a member can go to, from the lowest to the highest, with their own tier among them.
async fn choices(membership: &Membership, current: &Tier) -> laravel::Result<Vec<Tier>> {
    let for_sale = Tier::price.is_not_null() & Tier::currency.eq(&membership.currency);

    Tier::query()
        .filter(Tier::writer_id.eq(current.writer_id))
        .filter(Tier::id.eq(current.id) | for_sale)
        .order_by(Tier::level)
        .get()
        .await
}

fn standing(tier: &Tier, current: &Tier, membership: &Membership) -> Standing {
    if tier.id == current.id {
        Standing::Current
    } else if Some(tier.id) == membership.next_tier_id {
        Standing::Next
    } else if tier.level > current.level {
        Standing::Higher
    } else {
        Standing::Lower
    }
}

/// The tier a member has, the tier they picked, and how the second stands to the first.
/// Picking the tier they already have only makes sense while a lower one waits.
async fn choice(membership: &Membership, tier_id: u64) -> laravel::Result<(Tier, Tier, Standing)> {
    let current = membership.tier().first_or_fail().await?;
    let chosen = choices(membership, &current)
        .await?
        .into_iter()
        .find(|tier| tier.id == tier_id);
    let Some(chosen) = chosen else {
        invalid!(tier_id => "Pick one of the tiers of this writer.");
    };
    let standing = standing(&chosen, &current, membership);

    if standing == Standing::Next || (standing == Standing::Current && membership.next_tier_id.is_none()) {
        invalid!(tier_id => "That is the tier you already chose.");
    }

    Ok((current, chosen, standing))
}

/// What the member pays for the tier they have. While a change to a lower tier waits, Stripe already
/// holds the lower price, and the price of the tier they keep is written on the subscription.
fn price_now(membership: &Membership, current: &Tier, subscription: &Subscription) -> u32 {
    if membership.next_tier_id.is_none() {
        return membership.price;
    }

    let written = subscription
        .metadata
        .tier_price
        .as_deref()
        .and_then(|price| price.parse().ok());

    written.or(current.price).unwrap_or(membership.price)
}
