use laravel::event::{Event, listener};
use laravel::mail;
use laravel::prelude::*;

use crate::events::{ExampleEvent, MembershipFellBehind};
use crate::mail::PaymentFailed;
use crate::models::{Membership, Tier};

#[listener]
pub async fn handle_example(event: Event<ExampleEvent>) {
    tracing::info!(id = event.id, "Example event received");
}

#[listener]
pub async fn tell_the_reader_that_a_payment_failed(event: Event<MembershipFellBehind>) -> laravel::Result<()> {
    let membership = Membership::query()
        .with((Membership::user, Membership::tier.with(Tier::writer)))
        .find_or_fail(event.membership_id)
        .await?;

    mail::to(&membership.user)
        .queue(PaymentFailed::new(&membership)?)
        .await?;

    Ok(())
}
