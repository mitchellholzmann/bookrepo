use laravel::config::Section;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::config::payments::Payments;
use crate::config::services::Stripe;
use crate::http::handlers::support;
use crate::models::{Membership, User};
use crate::support::stripe;

#[laravel::query]
pub struct Return {
    session_id: String,
}

/// The page where a member gives a new way to pay. Stripe shows its form inside it and charges nothing.
pub async fn edit(
    Authenticated(user): Authenticated<User>,
    config: Section<Stripe>,
    payments: Section<Payments>,
) -> laravel::Result<Page> {
    let Some(key) = config.key().filter(|_| config.is_set()) else {
        return Err(laravel::abort(404));
    };
    let customer = paying_customer(&user).await?;

    let saved = stripe::payment_methods(&customer).await?;
    // Stripe puts the id of the checkout in the place of the text between the braces.
    let return_url = format!("{}?session_id={{CHECKOUT_SESSION_ID}}", route!(show)?);
    let client_secret = stripe::start_payment_method_checkout(&customer, &payments.currency(), &return_url).await?;

    head::merge(Head::new().title("Change your payment method"));

    Ok(inertia::render(
        "payment-method/Edit",
        props! {
            stripe_key => key,
            client_secret,
            payment_methods => saved
                .iter()
                .map(|method| {
                    json!({
                        "kind": method.kind,
                        "card": method.card.as_ref().map(|card| {
                            json!({
                                "brand": card.brand,
                                "last4": card.last4,
                                "exp_month": card.exp_month,
                                "exp_year": card.exp_year,
                            })
                        }),
                    })
                })
                .collect::<Vec<_>>(),
        },
    ))
}

/// Where Stripe sends a member back to after the form. Every running membership goes over to the new
/// way to pay, and the ways to pay that Stripe kept before are forgotten.
pub async fn show(Authenticated(user): Authenticated<User>, Query(query): Query<Return>) -> laravel::Result<Redirect> {
    let Some(checkout) = stripe::checkout_session(&query.session_id).await? else {
        return Err(laravel::abort(404));
    };
    laravel::abort_unless(
        checkout.mode == "setup" && checkout.customer.is_some() && checkout.customer == user.stripe_customer_id,
        404,
    )?;
    let customer = paying_customer(&user).await?;

    let saved = checkout
        .setup_intent
        .filter(|setup| checkout.status == "complete" && setup.status == "succeeded")
        .and_then(|setup| setup.payment_method);
    let Some(payment_method) = saved else {
        return Ok(redirect!(edit));
    };

    // An old link back from Stripe names a way to pay that was replaced since.
    let kept = stripe::payment_methods(&customer).await?;
    if !kept.iter().any(|method| method.id == payment_method) {
        return Ok(redirect!(edit));
    }

    stripe::pay_with(&customer, &payment_method).await?;

    let mut refused = false;

    for membership in user.memberships().filter(Membership::is_running()).get().await? {
        let subscription = stripe::pay_subscription_with(&membership.stripe_subscription_id, &payment_method).await?;

        // A payment that failed before is tried again at once, now that there is a new way to pay.
        if let ("past_due", Some(invoice)) = (subscription.status.as_str(), &subscription.latest_invoice) {
            if stripe::pay_invoice(invoice).await? {
                Membership::sync(&stripe::subscription(&subscription.id).await?).await?;
            } else {
                refused = true;
            }
        }
    }

    for old in kept {
        if old.id != payment_method {
            stripe::forget_payment_method(&old.id).await?;
        }
    }

    let status = if refused {
        "Your new payment method is saved, but the payment that was still open did not come through with it."
    } else {
        "Your new payment method is saved. Your memberships are paid with it from now on."
    };

    Ok(redirect!(support::index).with("status", status))
}

/// The customer a reader is at Stripe. Only a reader with a membership that runs has a way to pay to change.
async fn paying_customer(user: &User) -> laravel::Result<String> {
    let member = user.memberships().filter(Membership::is_running()).exists().await?;

    match &user.stripe_customer_id {
        Some(customer) if member => Ok(customer.clone()),
        _ => Err(laravel::abort(404)),
    }
}
