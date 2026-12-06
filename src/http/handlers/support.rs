use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Membership, Tier, User};

/// What a reader pays writers for: their memberships, the running ones first.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let mut memberships = user
        .memberships()
        .filter(Membership::has_started())
        .with((Membership::tier.with(Tier::writer), Membership::next_tier))
        .order_by(Membership::id.desc())
        .get()
        .await?;
    memberships.sort_by_key(|membership| !membership.runs());

    head::merge(Head::new().title("Your support"));

    Ok(inertia::render(
        "support/Index",
        props! {
            memberships => memberships
                .iter()
                .map(|membership| {
                    json!({
                        "id": membership.id,
                        "tier": membership.tier.name,
                        "next_tier": membership.next_tier.as_ref().map(|tier| &tier.name),
                        "writer": {
                            "pen_name": membership.tier.writer.pen_name,
                            "slug": membership.tier.writer.slug,
                        },
                        "price": membership.price,
                        "currency": membership.currency,
                        "state": membership.state(),
                        "renews_at": membership.renews_at,
                        "ended_at": membership.ended_at,
                    })
                })
                .collect::<Vec<_>>(),
        },
    ))
}
