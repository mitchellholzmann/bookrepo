use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::json;

use crate::models::{AccessGrant, Tier, TierPolicy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NewSupporter {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required, label = "tier")]
    tier_id: u64,
    ends_at: Option<Timestamp>,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let writer = user.writer().first_or_fail().await?;
    let grants = writer
        .access_grants()
        .with((AccessGrant::user, AccessGrant::tier))
        .order_by(AccessGrant::id.desc())
        .get()
        .await?;

    head::merge(Head::new().title("Supporters"));

    Ok(inertia::render(
        "writing/supporters/Index",
        props! {
            supporters => grants
                .iter()
                .map(|grant| {
                    json!({
                        "id": grant.id,
                        "name": grant.user.name,
                        "email": grant.user.email,
                        "tier": grant.tier.name,
                        "ends_at": grant.ends_at,
                        "ended": grant.has_ended(),
                        "paid": grant.membership_id.is_some(),
                    })
                })
                .collect::<Vec<_>>(),
        },
    ))
}

pub async fn create(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let writer = user.writer().first_or_fail().await?;
    let tiers = writer.tiers().order_by(Tier::level).get().await?;

    head::merge(Head::new().title("Give a tier"));

    Ok(inertia::render(
        "writing/supporters/Create",
        props! {
            tiers => tiers
                .iter()
                .map(|tier| json!({ "id": tier.id, "name": tier.name }))
                .collect::<Vec<_>>(),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<NewSupporter>,
) -> laravel::Result<Redirect> {
    let writer = user.writer().first_or_fail().await?;

    let Some(tier) = writer.tiers().find(form.tier_id).await? else {
        invalid!(tier_id => "Pick one of your tiers.");
    };
    let Some(reader) = User::query().filter(User::email.eq(&form.email)).first().await? else {
        invalid!(email => "No reader has an account with this email address.");
    };
    if form.ends_at.is_some_and(|end| end <= laravel::now().timestamp()) {
        invalid!(ends_at => "Pick a day that is still to come.");
    }

    // A reader has one tier by hand with a writer. Giving another one replaces it.
    // A tier that comes with a paid membership stays as it is.
    let current = writer
        .access_grants()
        .filter(AccessGrant::user_id.eq(reader.id) & AccessGrant::membership_id.is_null())
        .first()
        .await?;

    match current {
        Some(mut grant) => {
            update!(grant {
                tier_id: tier.id,
                ends_at: form.ends_at
            })
            .await?;
        }
        None => {
            create!(AccessGrant {
                user: &reader,
                tier: &tier,
                ends_at: form.ends_at
            })
            .await?;
        }
    }

    Ok(redirect!(index).with("status", format!("{} now has the tier {}.", reader.name, tier.name)))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, grant: AccessGrant) -> laravel::Result<Redirect> {
    let tier = grant.tier().first_or_fail().await?;
    user.authorize(TierPolicy::update, &tier).await?;
    // A tier that a reader pays for ends with their membership, not by hand.
    laravel::abort_if(grant.membership_id.is_some(), 403)?;

    let reader = grant.user().first_or_fail().await?;
    grant.delete().await?;

    Ok(redirect!(index).with(
        "status",
        format!("{} no longer has the tier {}.", reader.name, tier.name),
    ))
}
