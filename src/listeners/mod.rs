use laravel::event::{Event, listener};
use laravel::mail;
use laravel::prelude::*;

use crate::events::{DonationReceived, ExampleEvent, MembershipFellBehind, PurchasePaid};
use crate::mail::{DonationArrived, PaymentFailed, PaymentReceipt};
use crate::models::{Donation, Membership, Payment, Purchase, Tier, Writer};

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

#[listener]
pub async fn send_the_giver_of_a_donation_a_receipt(event: Event<DonationReceived>) -> laravel::Result<()> {
    let donation = Donation::find_or_fail(event.donation_id).await?;
    let payment = Payment::query()
        .filter(Payment::donation_id.eq(donation.id))
        .first_or_fail()
        .await?;

    mail::to(donation.email.as_str())
        .queue(PaymentReceipt::new(&payment).await?)
        .await?;

    Ok(())
}

#[listener]
pub async fn tell_the_writer_about_a_donation(event: Event<DonationReceived>) -> laravel::Result<()> {
    let donation = Donation::find_or_fail(event.donation_id).await?;
    let payment = Payment::query()
        .filter(Payment::donation_id.eq(donation.id))
        .first_or_fail()
        .await?;
    let writer = Writer::query()
        .with(Writer::user)
        .find_or_fail(donation.writer_id)
        .await?;

    mail::to(&writer.user)
        .queue(DonationArrived::new(&donation, &payment)?)
        .await?;

    Ok(())
}

#[listener]
pub async fn send_the_buyer_a_receipt(event: Event<PurchasePaid>) -> laravel::Result<()> {
    let purchase = Purchase::query()
        .with(Purchase::user)
        .find_or_fail(event.purchase_id)
        .await?;
    let payment = Payment::query()
        .filter(Payment::purchase_id.eq(purchase.id))
        .first_or_fail()
        .await?;

    mail::to(&purchase.user)
        .queue(PaymentReceipt::new(&payment).await?)
        .await?;

    Ok(())
}
