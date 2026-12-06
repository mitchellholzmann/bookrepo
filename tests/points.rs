use std::collections::BTreeMap;

use app::jobs::{RecordPayment, RecordRefund};
use app::models::{Membership, Payment, PointChange, PointEntry, Refund, Tier, User, Writer};
use laravel::http::client::{self, HttpFake};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;
use spatie_laravel_stripe_webhooks::webhook_client::WebhookCall;

fn taking_payments() -> Application {
    app::testing::configure()
        .with_envs([("STRIPE_KEY", "pk_test_example"), ("STRIPE_SECRET", "sk_test_example")])
        .create()
}

/// A reader who pays for the tier Patron of Ada Quill, which comes with five points a month.
/// Stripe knows the membership as `sub_test`.
async fn member() -> laravel::Result<(User, Tier, Membership)> {
    let reader = User::factory().create().await?;
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let tier = create!(Tier::factory() { writer: &writer, name: "Patron", level: 2, points: 5_u32 }).await?;
    let membership = create!(Membership::factory() {
        user: &reader,
        tier: &tier,
        stripe_subscription_id: "sub_test",
    })
    .await?;

    Ok((reader, tier, membership))
}

/// Stripe, where the subscription `sub_test` is of this reader and for this tier.
fn stripe_with(reader: &User, tier: &Tier) -> HttpFake {
    let now = laravel::now().timestamp().as_second();

    client::fake()
        .with(
            "api.stripe.com/v1/subscriptions/sub_test",
            json!({
                "id": "sub_test",
                "status": "active",
                "cancel_at_period_end": false,
                "ended_at": null,
                "metadata": { "user_id": reader.id.to_string(), "tier_id": tier.id.to_string() },
                "items": { "data": [{
                    "id": "si_test",
                    "current_period_start": now,
                    "current_period_end": now + 30 * 86_400,
                    "price": { "unit_amount": 500, "currency": "eur" },
                }] },
            }),
        )
        .with(
            "api.stripe.com/v1/invoice_payments*",
            json!({ "object": "list", "has_more": false, "data": [{ "id": "inpay_test", "invoice": "in_test", "status": "paid" }] }),
        )
        .prevent_stray_requests()
}

fn webhook_call(kind: &str, object: Value) -> WebhookCall {
    let moment = laravel::now().timestamp().to_string();

    WebhookCall {
        id: 1,
        name: "stripe".into(),
        url: "http://localhost/api/stripe/webhook".into(),
        headers: BTreeMap::new(),
        payload: json!({ "id": "evt_test", "type": kind, "data": { "object": object } }),
        attachments: None,
        exception: None,
        created_at: moment.clone(),
        updated_at: moment,
    }
}

/// Stripe reports that the invoice `in_test` for a month of the membership `sub_test` is paid.
async fn report_a_paid_month(app: &Application) {
    let invoice = json!({
        "id": "in_test",
        "number": "TEST-0001",
        "currency": "eur",
        "amount_paid": 500,
        "status": "paid",
        "status_transitions": { "paid_at": laravel::now().timestamp().as_second() },
        "parent": { "subscription_details": { "subscription": "sub_test" } },
    });

    app.job(RecordPayment {
        webhook_call: webhook_call("invoice.paid", invoice),
    })
    .await
    .assert_succeeded();
}

/// Stripe reports that an amount of the payment for the invoice `in_test` went back.
async fn report_a_refund(app: &Application, id: &str, amount: u32) {
    let refund = json!({
        "id": id,
        "object": "refund",
        "amount": amount,
        "charge": "ch_test",
        "created": laravel::now().timestamp().as_second(),
        "currency": "eur",
        "metadata": {},
        "payment_intent": "pi_test",
        "reason": null,
        "status": "succeeded",
    });

    app.job(RecordRefund {
        webhook_call: webhook_call("refund.created", refund),
    })
    .await
    .assert_succeeded();
}

/// The payment for a month of a membership that is over, with the points that came with it.
async fn earlier_month(reader: &User, membership: &Membership, tier: &Tier) -> laravel::Result<PointEntry> {
    let payment = create!(Payment::factory() {
        user: reader,
        writer_id: tier.writer_id,
        membership: membership,
        stripe_invoice_id: "in_test",
        paid_at: laravel::now().minus(40.days()).timestamp(),
    })
    .await?;
    create!(Payment::factory() { user: reader, writer_id: tier.writer_id, membership: membership }).await?;

    create!(PointEntry::factory() {
        user: reader,
        writer_id: tier.writer_id,
        payment_id: Some(payment.id),
    })
    .await
}

#[laravel::test(app = taking_payments)]
async fn a_paid_month_brings_the_points_of_the_tier(app: Application) -> laravel::Result<()> {
    let (reader, tier, _) = member().await?;
    let _http = stripe_with(&reader, &tier);
    app.freeze_second();

    report_a_paid_month(&app).await;

    let payment = Payment::query().first_or_fail().await?;
    let earned = PointEntry::query().first_or_fail().await?;

    assert_eq!(earned.user_id, reader.id);
    assert_eq!(earned.writer_id, tier.writer_id);
    assert_eq!(earned.kind, PointChange::Earned);
    assert_eq!(earned.amount, 5);
    assert_eq!(earned.remaining, 5);
    assert_eq!(earned.payment_id, Some(payment.id));
    assert_eq!(earned.expires_at, Some(laravel::now().plus(3.months()).timestamp()));
    assert_eq!(PointEntry::balance(reader.id, tier.writer_id).await?, 5);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_payment_brings_its_points_once(app: Application) -> laravel::Result<()> {
    let (reader, tier, _) = member().await?;
    let _http = stripe_with(&reader, &tier);

    report_a_paid_month(&app).await;
    report_a_paid_month(&app).await;

    let payment = Payment::query().first_or_fail().await?;

    assert!(PointEntry::earn(&payment).await?.is_none());
    app.assert_database_count("point_entries", 1).await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_writer_without_points_on_a_tier_gives_none(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let tier = create!(Tier::factory() { name: "Patron" }).await?;
    create!(Membership::factory() { user: &reader, tier: &tier, stripe_subscription_id: "sub_test" }).await?;
    let http = client::fake().prevent_stray_requests();

    report_a_paid_month(&app).await;

    app.assert_database_count("payments", 1).await;
    app.assert_database_empty("point_entries").await;
    assert!(http.sent().is_empty());

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn the_points_are_those_of_the_tier_the_month_was_paid_for(app: Application) -> laravel::Result<()> {
    let (reader, patron, mut membership) = member().await?;
    let friend = create!(Tier::factory() {
        writer_id: patron.writer_id,
        name: "Friend",
        level: 3,
        points: 12_u32,
    })
    .await?;
    // The reader went up a tier at Stripe, and the payment for it is reported before the change is.
    let _http = stripe_with(&reader, &friend);

    report_a_paid_month(&app).await;

    membership.refresh().await?;
    assert_eq!(membership.tier_id, friend.id);
    assert_eq!(PointEntry::balance(reader.id, patron.writer_id).await?, 12);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_month_of_a_tier_without_points_brings_none(app: Application) -> laravel::Result<()> {
    let (reader, patron, _) = member().await?;
    let free = create!(Tier::factory() { writer_id: patron.writer_id, name: "Reader", level: 1 }).await?;
    let _http = stripe_with(&reader, &free);

    report_a_paid_month(&app).await;

    app.assert_database_count("payments", 1).await;
    app.assert_database_empty("point_entries").await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_payment_that_went_back_brings_no_points(app: Application) -> laravel::Result<()> {
    let (reader, tier, membership) = member().await?;
    let _http = stripe_with(&reader, &tier);
    let payment = create!(Payment::factory() {
        user: &reader,
        writer_id: tier.writer_id,
        membership: &membership,
    })
    .await?;
    create!(Refund::factory() { payment: &payment, amount: 500_u32 }).await?;

    assert!(PointEntry::earn(&payment).await?.is_none());
    app.assert_database_empty("point_entries").await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn points_that_were_not_used_go_back_when_the_month_is_refunded(app: Application) -> laravel::Result<()> {
    let (reader, tier, membership) = member().await?;
    let _http = stripe_with(&reader, &tier);
    let mut earned = earlier_month(&reader, &membership, &tier).await?;
    laravel::model::update!(earned { remaining: 3_u32 }).await?;

    report_a_refund(&app, "re_whole", 500).await;
    report_a_refund(&app, "re_whole", 500).await;

    earned.refresh().await?;
    assert_eq!(earned.remaining, 0);
    assert_eq!(earned.amount, 5);
    assert_eq!(PointEntry::balance(reader.id, tier.writer_id).await?, 0);

    app.assert_database_count("point_entries", 2).await;
    app.assert_database_has(
        "point_entries",
        json!({
            "user_id": reader.id,
            "writer_id": tier.writer_id,
            "kind": "taken_back",
            "amount": -3,
            "remaining": 0,
            "payment_id": earned.payment_id,
        }),
    )
    .await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn points_stay_when_a_part_of_the_month_is_refunded(app: Application) -> laravel::Result<()> {
    let (reader, tier, membership) = member().await?;
    let _http = stripe_with(&reader, &tier);
    earlier_month(&reader, &membership, &tier).await?;

    report_a_refund(&app, "re_part", 200).await;

    assert_eq!(PointEntry::balance(reader.id, tier.writer_id).await?, 5);
    app.assert_database_count("point_entries", 1).await;

    Ok(())
}

#[laravel::test]
async fn points_run_out_three_months_after_they_came(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let writer = Writer::factory().create().await?;
    create!(PointEntry::factory() { user: &reader, writer: &writer }).await?;
    create!(PointEntry::factory() { user: &reader, amount: 9, remaining: 9_u32 }).await?;

    app.travel(89.days());
    assert_eq!(PointEntry::balance(reader.id, writer.id).await?, 5);

    app.travel(4.days());
    assert_eq!(PointEntry::balance(reader.id, writer.id).await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_reader_sees_their_points_and_how_they_came_and_went(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let now = laravel::now();

    // Ran out with two points left, a hundred days ago.
    create!(PointEntry::factory() {
        user: &reader,
        writer: &writer,
        remaining: 2_u32,
        expires_at: Some(now.minus(10.days()).timestamp()),
        created_at: now.minus(100.days()).timestamp(),
    })
    .await?;
    // Came in fifty days ago, and three of them are left.
    create!(PointEntry::factory() {
        user: &reader,
        writer: &writer,
        remaining: 3_u32,
        expires_at: Some(now.plus(40.days()).timestamp()),
        created_at: now.minus(50.days()).timestamp(),
    })
    .await?;
    // Came in twenty days ago and went back with a refund five days ago.
    create!(PointEntry::factory() {
        user: &reader,
        writer: &writer,
        remaining: 0_u32,
        expires_at: Some(now.plus(70.days()).timestamp()),
        created_at: now.minus(20.days()).timestamp(),
    })
    .await?;
    create!(PointEntry::factory() {
        user: &reader,
        writer: &writer,
        kind: PointChange::TakenBack,
        amount: -5,
        remaining: 0_u32,
        expires_at: None,
        created_at: now.minus(5.days()).timestamp(),
    })
    .await?;
    create!(PointEntry::factory() { user: &reader, writer: &writer }).await?;
    create!(PointEntry::factory() { writer: &writer }).await?;

    app.get("/points")
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .component("points/Index")
        .has_count("writers", 1)
        .equals("writers.0.pen_name", "Ada Quill")
        .equals("writers.0.slug", "ada-quill")
        .equals("writers.0.balance", 8)
        .equals("writers.0.expiring.points", 3)
        .has_count("writers.0.lines", 6)
        .equals("writers.0.lines.0.kind", "earned")
        .equals("writers.0.lines.0.amount", 5)
        .has("writers.0.lines.0.use_before")
        .equals("writers.0.lines.1.kind", "taken_back")
        .equals("writers.0.lines.1.amount", -5)
        .equals("writers.0.lines.2.kind", "expired")
        .equals("writers.0.lines.2.amount", -2)
        .equals("writers.0.lines.3.kind", "earned")
        .equals("writers.0.lines.3.use_before", json!(null))
        .equals("writers.0.lines.4.kind", "earned")
        .has("writers.0.lines.4.use_before")
        .equals("writers.0.lines.5.kind", "earned")
        .equals("writers.0.lines.5.use_before", json!(null));

    Ok(())
}

#[laravel::test]
async fn the_points_page_is_for_readers_who_are_logged_in(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;

    app.get("/points").await.assert_redirect_to("/login");
    app.get("/points")
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("writers", 0);

    Ok(())
}
