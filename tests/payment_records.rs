use std::collections::BTreeMap;

use app::jobs::RecordPayment;
use app::mail::PaymentReceipt;
use app::models::{Membership, Payment, Tier, User, Writer};
use app::support::stripe::Invoice;
use laravel::http::client;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;
use spatie_laravel_stripe_webhooks::webhook_client::WebhookCall;

const PAID_AT: i64 = 1_796_569_870;

fn taking_payments() -> Application {
    app::testing::configure()
        .with_envs([("STRIPE_KEY", "pk_test_example"), ("STRIPE_SECRET", "sk_test_example")])
        .create()
}

/// A reader who pays for the tier Patron of Ada Quill. Stripe knows the membership as `sub_test`.
async fn member() -> laravel::Result<(User, Tier, Membership)> {
    let reader = User::factory().create().await?;
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let tier = create!(Tier::factory() { writer: &writer, name: "Patron" }).await?;
    let membership = create!(Membership::factory() {
        user: &reader,
        tier: &tier,
        stripe_subscription_id: "sub_test",
    })
    .await?;

    Ok((reader, tier, membership))
}

/// The invoice `in_test` for a month of the membership `sub_test`, as Stripe reports it once it is paid.
fn invoice() -> Value {
    json!({
        "id": "in_test",
        "number": "TEST-0001",
        "currency": "eur",
        "amount_paid": 500,
        "status": "paid",
        "status_transitions": { "paid_at": PAID_AT },
        "parent": { "subscription_details": { "subscription": "sub_test" } },
    })
}

/// Stripe reports that an invoice is paid.
async fn report(app: &Application, invoice: Value) {
    let moment = laravel::now().timestamp().to_string();

    app.job(RecordPayment {
        webhook_call: WebhookCall {
            id: 1,
            name: "stripe".into(),
            url: "http://localhost/api/stripe/webhook".into(),
            headers: BTreeMap::new(),
            payload: json!({ "id": "evt_test", "type": "invoice.paid", "data": { "object": invoice } }),
            attachments: None,
            exception: None,
            created_at: moment.clone(),
            updated_at: moment,
        },
    })
    .await
    .assert_succeeded();
}

#[laravel::test]
async fn a_paid_invoice_of_a_membership_is_kept_as_a_payment(app: Application) -> laravel::Result<()> {
    let (reader, tier, membership) = member().await?;

    report(&app, invoice()).await;

    let payment = Payment::query().first_or_fail().await?;

    assert_eq!(payment.user_id, Some(reader.id));
    assert_eq!(payment.writer_id, tier.writer_id);
    assert_eq!(payment.membership_id, Some(membership.id));
    assert_eq!(payment.amount, 500);
    assert_eq!(payment.currency, "eur");
    assert_eq!(payment.stripe_invoice_id.as_deref(), Some("in_test"));
    assert_eq!(payment.number.as_deref(), Some("TEST-0001"));
    assert_eq!(payment.paid_at, Timestamp::from_second(PAID_AT)?);

    Ok(())
}

#[laravel::test]
async fn the_reader_gets_a_receipt_by_email(app: Application) -> laravel::Result<()> {
    let (reader, _, _) = member().await?;
    let mail = mail::fake();

    report(&app, invoice()).await;

    let payment = Payment::query().first_or_fail().await?;
    let receipt = format!("/receipts/{}?signature=", payment.id);

    mail.assert_queued_times::<PaymentReceipt>(1);
    mail.assert_queued_where::<PaymentReceipt>(|queued| {
        queued.has_to(&reader.email)
            && queued.subject() == "Your receipt for EUR 5.00 to Ada Quill"
            && queued.html().is_some_and(|html| {
                html.contains("Paid on 6 December 2026")
                    && html.contains("Membership of Ada Quill, tier Patron")
                    && html.contains("Invoice TEST-0001")
                    && html.contains(&receipt)
            })
            && queued
                .text()
                .is_some_and(|text| text.contains("EUR 5.00") && text.contains("/payments"))
    });

    Ok(())
}

#[laravel::test]
async fn an_invoice_that_stripe_reports_twice_is_kept_once(app: Application) -> laravel::Result<()> {
    member().await?;
    let mail = mail::fake();

    report(&app, invoice()).await;
    report(&app, invoice()).await;

    app.assert_database_count("payments", 1).await;
    mail.assert_queued_times::<PaymentReceipt>(1);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_payment_that_is_reported_before_its_membership_brings_the_membership_along(
    app: Application,
) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let tier = Tier::factory().create().await?;
    let http = client::fake()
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
                    "current_period_start": PAID_AT,
                    "current_period_end": PAID_AT + 30 * 86_400,
                    "price": { "unit_amount": 500, "currency": "eur" },
                }] },
            }),
        )
        .prevent_stray_requests();

    report(&app, invoice()).await;

    assert_eq!(http.sent().len(), 1);
    let membership = Membership::query().first_or_fail().await?;
    app.assert_database_has(
        "payments",
        json!({ "user_id": reader.id, "writer_id": tier.writer_id, "membership_id": membership.id }),
    )
    .await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn an_invoice_without_money_or_without_a_membership_of_this_site_is_left_alone(
    app: Application,
) -> laravel::Result<()> {
    member().await?;
    let mail = mail::fake();
    let _http = client::fake()
        .with(
            "api.stripe.com/v1/subscriptions/sub_of_something_else",
            json!({
                "id": "sub_of_something_else",
                "status": "active",
                "cancel_at_period_end": false,
                "ended_at": null,
                "metadata": {},
                "items": { "data": [{
                    "id": "si_test",
                    "current_period_start": PAID_AT,
                    "current_period_end": PAID_AT + 30 * 86_400,
                    "price": { "unit_amount": 500, "currency": "eur" },
                }] },
            }),
        )
        .prevent_stray_requests();

    let mut without_money = invoice();
    without_money["amount_paid"] = json!(0);
    let mut by_hand = invoice();
    by_hand["parent"] = json!(null);
    let mut of_something_else = invoice();
    of_something_else["parent"]["subscription_details"]["subscription"] = json!("sub_of_something_else");

    for invoice in [without_money, by_hand, of_something_else] {
        report(&app, invoice).await;
    }

    app.assert_database_empty("payments").await;
    mail.assert_nothing_sent();

    Ok(())
}

/// The file holds an invoice as Stripe sent it to a test account, with the ids replaced.
#[test]
fn the_invoice_stripe_really_sends_is_understood() -> Result<(), serde_json::Error> {
    let invoice: Invoice = serde_json::from_str(include_str!("fixtures/stripe/invoice.json"))?;

    assert_eq!(invoice.id, "in_test");
    assert_eq!(invoice.number.as_deref(), Some("TEST-0001"));
    assert_eq!(invoice.amount_paid, 500);
    assert_eq!(invoice.currency, "eur");
    assert_eq!(invoice.subscription(), Some("sub_test"));
    assert!(invoice.status_transitions.paid_at.is_some());

    Ok(())
}
