use laravel::config::Section;
use laravel::head::{self, Head};
use laravel::inertia::{self, props};
use laravel::model::update;
use laravel::prelude::*;
use serde_json::json;

use crate::config::services::Stripe;
use crate::http::handlers::writers;
use crate::models::{Membership, Tier, User, Writer};
use crate::support::stripe;

#[laravel::query]
pub struct Return {
    session_id: String,
}

/// The page where a reader pays for a tier. Stripe shows its form inside it.
pub async fn create(
    Authenticated(mut user): Authenticated<User>,
    config: Section<Stripe>,
    mut tier: Tier,
) -> laravel::Result<Response> {
    let (Some(key), Some(price), Some(currency)) = (config.key(), tier.price, tier.currency.clone()) else {
        return Err(laravel::abort(404));
    };
    laravel::abort_unless(config.is_set(), 404)?;

    let writer = tier.writer().first_or_fail().await?;

    if is_member(&user, &writer).await? {
        let status = format!("You already are a member of {}.", writer.pen_name);

        return Ok(redirect!(writers::show, &writer).with("status", status).into_response());
    }

    let customer = match user.stripe_customer_id.clone() {
        Some(customer) => customer,
        None => {
            let customer = stripe::create_customer(&user).await?;
            update!(user {
                stripe_customer_id: Some(customer.clone())
            })
            .await?;

            customer
        }
    };
    let product = match tier.stripe_product_id.clone() {
        Some(product) => product,
        None => {
            let product = stripe::create_product(&tier).await?;
            update!(tier {
                stripe_product_id: Some(product.clone())
            })
            .await?;

            product
        }
    };

    // Stripe puts the id of the checkout in the place of the text between the braces.
    let return_url = format!("{}?session_id={{CHECKOUT_SESSION_ID}}", route!(show, &tier)?);
    let checkout =
        stripe::start_membership_checkout(&customer, &product, &user, &tier, price, &currency, &return_url).await?;

    head::merge(Head::new().title(format!("Become a member · {}", writer.pen_name)));

    Ok(inertia::render(
        "tiers/membership/Create",
        props! {
            tier => json!({
                "name": tier.name,
                "description": tier.description,
                "price": price,
                "currency": currency,
            }),
            writer => json!({ "pen_name": writer.pen_name, "slug": writer.slug }),
            stripe_key => key,
            client_secret => checkout.client_secret,
        },
    )
    .into_response())
}

/// Where Stripe sends a reader back to after the checkout.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    tier: Tier,
    Query(query): Query<Return>,
) -> laravel::Result<Redirect> {
    let Some(checkout) = stripe::checkout_session(&query.session_id).await? else {
        return Err(laravel::abort(404));
    };
    laravel::abort_unless(
        checkout.customer.is_some() && checkout.customer == user.stripe_customer_id,
        404,
    )?;

    if checkout.status != "complete" {
        return Ok(redirect!(create, &tier));
    }

    // Stripe reports the subscription too, but that can arrive after the reader is back.
    if let Some(subscription) = &checkout.subscription {
        Membership::sync(subscription).await?;
    }

    let writer = tier.writer().first_or_fail().await?;
    let status = format!(
        "Thank you! You are now a member of {} with the tier {}.",
        writer.pen_name, tier.name
    );

    Ok(redirect!(writers::show, &writer).with("status", status))
}

async fn is_member(user: &User, writer: &Writer) -> laravel::Result<bool> {
    user.memberships()
        .filter(Membership::is_running())
        .has_where(Membership::tier, Tier::writer_id.eq(writer.id))
        .exists()
        .await
}
