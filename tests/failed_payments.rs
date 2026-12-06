use app::mail::PaymentFailed;
use app::models::{Membership, Tier, User, Writer};
use app::support::stripe::Subscription;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

const DAY: i64 = 86_400;

/// A reader and the tier Patron of Ada Quill.
async fn reader_and_tier() -> laravel::Result<(User, Tier)> {
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let tier = create!(Tier::factory() { writer: &writer, name: "Patron" }).await?;

    Ok((User::factory().create().await?, tier))
}

/// Stripe reports the subscription of the reader in this state, in a paid month that started `started` days ago.
async fn report(reader: &User, tier: &Tier, status: &str, started: i64) -> laravel::Result<Option<Membership>> {
    let start = laravel::now().timestamp().as_second() - started * DAY;
    let subscription = json!({
        "id": "sub_test",
        "status": status,
        "cancel_at_period_end": false,
        "ended_at": if status == "canceled" { json!(start) } else { json!(null) },
        "metadata": { "user_id": reader.id.to_string(), "tier_id": tier.id.to_string() },
        "items": { "data": [{
            "id": "si_test",
            "current_period_start": start,
            "current_period_end": start + 30 * DAY,
            "price": { "unit_amount": 750, "currency": "eur" },
        }] },
    });

    Membership::sync(&serde_json::from_value::<Subscription>(subscription)?).await
}

#[laravel::test]
async fn a_reader_is_told_once_that_a_payment_failed(_app: Application) -> laravel::Result<()> {
    let (reader, tier) = reader_and_tier().await?;
    let mail = mail::fake();

    report(&reader, &tier, "active", 30).await?;
    mail.assert_nothing_sent();

    report(&reader, &tier, "past_due", 0).await?;

    mail.assert_queued_times::<PaymentFailed>(1);
    mail.assert_queued_where::<PaymentFailed>(|queued| {
        queued.has_to(&reader.email)
            && queued.subject() == "Your payment to Ada Quill did not come through"
            && queued.html().is_some_and(|html| {
                html.contains("The payment of EUR 7.50 for your membership of Ada Quill failed")
                    && html.contains("you keep the tier Patron")
                    && html.contains("/payment-method/edit")
                    && html.contains("/support")
            })
    });

    // Stripe tried again and reports the same state.
    report(&reader, &tier, "past_due", 2).await?;

    mail.assert_queued_times::<PaymentFailed>(1);

    Ok(())
}

#[laravel::test]
async fn a_reader_is_told_again_when_a_later_payment_fails(_app: Application) -> laravel::Result<()> {
    let (reader, tier) = reader_and_tier().await?;
    let mail = mail::fake();

    report(&reader, &tier, "past_due", 0).await?;
    report(&reader, &tier, "active", 1).await?;
    report(&reader, &tier, "past_due", 0).await?;

    mail.assert_queued_times::<PaymentFailed>(2);

    Ok(())
}

#[laravel::test]
async fn a_membership_that_goes_on_or_ends_is_not_reported_as_a_failed_payment(
    _app: Application,
) -> laravel::Result<()> {
    let (reader, tier) = reader_and_tier().await?;
    let mail = mail::fake();

    report(&reader, &tier, "active", 30).await?;
    report(&reader, &tier, "active", 0).await?;
    report(&reader, &tier, "canceled", 5).await?;

    mail.assert_queued_times::<PaymentFailed>(0);

    Ok(())
}
