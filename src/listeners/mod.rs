use laravel::event::{Event, listener};
use laravel::mail;
use laravel::prelude::*;

use crate::events::{
    ContributionReceived, DonationReceived, ExampleEvent, MembershipEnded, MembershipFellBehind, PointsReturned,
    PurchasePaid, RefundGiven,
};
use crate::mail::{DonationArrived, MembershipOver, PaymentFailed, PaymentReceipt, PaymentRefunded, PointsCameBack};
use crate::models::{Contribution, Donation, Membership, Payment, PointEntry, Purchase, Refund, Tier, Writer};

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
pub async fn tell_the_reader_that_a_membership_ended(event: Event<MembershipEnded>) -> laravel::Result<()> {
    let membership = Membership::query()
        .with((Membership::user, Membership::tier.with(Tier::writer)))
        .find_or_fail(event.membership_id)
        .await?;

    // A reader whose month was given back has read in the email about the refund that the membership ended.
    if let Some(payment) = membership.newest_payment().await?
        && payment.refunded().await? >= payment.amount
    {
        return Ok(());
    }

    mail::to(&membership.user)
        .queue(MembershipOver::new(&membership, event.why)?)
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
pub async fn send_the_giver_of_a_contribution_a_receipt(event: Event<ContributionReceived>) -> laravel::Result<()> {
    let contribution = Contribution::find_or_fail(event.contribution_id).await?;
    let payment = Payment::query()
        .filter(Payment::contribution_id.eq(contribution.id))
        .first_or_fail()
        .await?;

    mail::to(contribution.email.as_str())
        .queue(PaymentReceipt::new(&payment).await?)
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

#[listener]
pub async fn tell_who_paid_about_a_refund(event: Event<RefundGiven>) -> laravel::Result<()> {
    let refund = Refund::query()
        .with(Refund::payment)
        .find_or_fail(event.refund_id)
        .await?;
    let payment: &Payment = &refund.payment;
    let email = PaymentRefunded::new(&refund, payment).await?;

    // Someone who gave without an account left their address with what they gave.
    match payment.user().first().await? {
        Some(reader) => mail::to(&reader).queue(email).await?,
        None => {
            let address = match payment.contribution().first().await? {
                Some(contribution) => contribution.email,
                None => payment.donation().first_or_fail().await?.email,
            };

            mail::to(address.as_str()).queue(email).await?
        }
    };

    Ok(())
}

#[listener]
pub async fn tell_the_reader_that_points_came_back(event: Event<PointsReturned>) -> laravel::Result<()> {
    let returned = PointEntry::query()
        .with(PointEntry::user)
        .find_or_fail(event.entry_id)
        .await?;

    mail::to(&returned.user)
        .queue(PointsCameBack::new(&returned).await?)
        .await?;

    Ok(())
}
