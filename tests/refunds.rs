use std::collections::BTreeMap;

use app::jobs::RecordRefund;
use app::models::{Chapter, Donation, Membership, Payment, Purchase, Refund, ReleaseMode, Story, User, Writer};
use laravel::http::client::{self, HttpFake};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;
use spatie_laravel_stripe_webhooks::webhook_client::WebhookCall;

const REFUNDED_AT: i64 = 1_796_579_667;

fn taking_payments() -> Application {
    app::testing::configure()
        .with_envs([("STRIPE_KEY", "pk_test_example"), ("STRIPE_SECRET", "sk_test_example")])
        .create()
}

/// A donation of 7.50 to Ada Quill. Stripe knows its payment as `pi_gift`.
async fn donation() -> laravel::Result<Payment> {
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let donation = create!(Donation::factory() { writer: &writer }).await?;

    create!(Payment {
        writer_id: writer.id,
        donation_id: Some(donation.id),
        amount: 750_u32,
        currency: "eur",
        stripe_payment_intent_id: Some("pi_gift".to_string()),
        paid_at: laravel::now().minus(2.days()).timestamp(),
        ..
    })
    .await
}

/// A month of a membership that a reader paid. Stripe knows its invoice as `in_month`.
async fn month() -> laravel::Result<Payment> {
    let reader = User::factory().create().await?;
    let membership = create!(Membership::factory() { user: &reader }).await?;

    create!(Payment::factory() {
        user: &reader,
        membership: &membership,
        stripe_invoice_id: "in_month",
    })
    .await
}

/// A story of Ada Quill whose two chapters stay closed for a month, and a reader who bought
/// either the second chapter or the whole story for 12.00. Stripe knows the payment as `pi_buy`.
async fn bought(whole_story: bool) -> laravel::Result<(User, Vec<Chapter>)> {
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let story = create!(Story::factory() {
        writer: &writer,
        title: "The Lighthouse",
        release_mode: ReleaseMode::ByDays,
        public_wait: 30u32,
    })
    .await?;
    let mut chapters = Vec::new();

    for position in 1..=2 {
        chapters.push(
            create!(Chapter::factory() {
                story: &story,
                position: position,
                published_at: Some(laravel::now().minus(1.day()).timestamp()),
            })
            .await?,
        );
    }

    let reader = User::factory().create().await?;
    let purchase = create!(Purchase::factory() {
        user: &reader,
        story: &story,
        chapter_id: (!whole_story).then_some(chapters[1].id),
    })
    .await?;

    create!(Payment {
        user_id: Some(reader.id),
        writer_id: writer.id,
        purchase_id: Some(purchase.id),
        amount: 1200_u32,
        currency: "eur",
        stripe_payment_intent_id: Some("pi_buy".to_string()),
        paid_at: laravel::now().timestamp(),
        ..
    })
    .await?;

    Ok((reader, chapters))
}

/// The page a reader gets when they open a chapter: the chapter itself, or the one that says it is closed.
async fn opens(app: &Application, reader: &User, chapter: &Chapter, component: &str) {
    app.get(format!("/stories/the-lighthouse/chapters/{}", chapter.id))
        .acting_as(reader)
        .await
        .assert_inertia()
        .component(component);
}

/// A refund of a payment, as Stripe reports it.
fn refund(id: &str, payment_intent: &str, amount: u32, status: &str) -> Value {
    json!({
        "id": id,
        "object": "refund",
        "amount": amount,
        "charge": "ch_test",
        "created": REFUNDED_AT,
        "currency": "eur",
        "metadata": {},
        "payment_intent": payment_intent,
        "reason": null,
        "status": status,
    })
}

/// Stripe, saying which invoice the payment `pi_month` paid. It knows no invoice for any other payment.
fn stripe() -> HttpFake {
    client::fake()
        .with(
            "api.stripe.com/v1/invoice_payments*pi_month*",
            json!({ "object": "list", "has_more": false, "data": [{
                "id": "inpay_test",
                "invoice": "in_month",
                "payment": { "type": "payment_intent", "payment_intent": "pi_month" },
                "status": "paid",
            }] }),
        )
        .with(
            "api.stripe.com/v1/invoice_payments*",
            json!({ "object": "list", "has_more": false, "data": [] }),
        )
        .prevent_stray_requests()
}

/// Stripe reports a refund.
async fn report(app: &Application, kind: &str, refund: Value) {
    let moment = laravel::now().timestamp().to_string();

    app.job(RecordRefund {
        webhook_call: WebhookCall {
            id: 1,
            name: "stripe".into(),
            url: "http://localhost/api/stripe/webhook".into(),
            headers: BTreeMap::new(),
            payload: json!({ "id": "evt_test", "type": kind, "data": { "object": refund } }),
            attachments: None,
            exception: None,
            created_at: moment.clone(),
            updated_at: moment,
        },
    })
    .await
    .assert_succeeded();
}

#[laravel::test(app = taking_payments)]
async fn a_refund_that_stripe_reports_is_kept_with_its_payment(app: Application) -> laravel::Result<()> {
    let payment = donation().await?;
    let http = stripe();

    report(&app, "refund.created", refund("re_gift", "pi_gift", 750, "succeeded")).await;

    let kept = Refund::query().first_or_fail().await?;

    assert_eq!(kept.payment_id, payment.id);
    assert_eq!(kept.amount, 750);
    assert_eq!(kept.currency, "eur");
    assert_eq!(kept.stripe_refund_id, "re_gift");
    assert_eq!(kept.refunded_at, Timestamp::from_second(REFUNDED_AT)?);

    // A payment that was made once is known by Stripe's id of it, so Stripe is not asked anything.
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn the_refund_of_a_month_of_a_membership_is_found_through_its_invoice(app: Application) -> laravel::Result<()> {
    let payment = month().await?;
    let http = stripe();

    report(&app, "refund.created", refund("re_month", "pi_month", 500, "succeeded")).await;

    app.assert_database_has(
        "refunds",
        json!({ "payment_id": payment.id, "amount": 500, "stripe_refund_id": "re_month" }),
    )
    .await;
    http.assert_sent(|request| {
        request.url().contains("/v1/invoice_payments")
            && request.url().contains("pi_month")
            && request.url().contains("status=paid")
    });

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_refund_is_kept_once_however_often_stripe_reports_it(app: Application) -> laravel::Result<()> {
    donation().await?;
    let _http = stripe();

    report(&app, "refund.created", refund("re_gift", "pi_gift", 750, "pending")).await;
    report(&app, "refund.updated", refund("re_gift", "pi_gift", 750, "succeeded")).await;
    report(&app, "refund.updated", refund("re_gift", "pi_gift", 750, "succeeded")).await;

    app.assert_database_count("refunds", 1).await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_payment_can_be_given_back_in_parts(app: Application) -> laravel::Result<()> {
    let payment = donation().await?;
    let _http = stripe();

    report(&app, "refund.created", refund("re_part", "pi_gift", 250, "succeeded")).await;
    report(&app, "refund.created", refund("re_rest", "pi_gift", 500, "succeeded")).await;

    app.assert_database_has("refunds", json!({ "payment_id": payment.id, "amount": 250 }))
        .await;
    app.assert_database_has("refunds", json!({ "payment_id": payment.id, "amount": 500 }))
        .await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_refund_that_did_not_go_through_or_is_of_an_unknown_payment_is_left_alone(
    app: Application,
) -> laravel::Result<()> {
    donation().await?;
    let _http = stripe();

    for status in ["failed", "canceled", "requires_action"] {
        report(&app, "refund.updated", refund("re_gift", "pi_gift", 750, status)).await;
    }
    report(&app, "refund.created", refund("re_other", "pi_other", 750, "succeeded")).await;

    let mut without_payment = refund("re_loose", "pi_gift", 750, "succeeded");
    without_payment["payment_intent"] = json!(null);
    report(&app, "refund.created", without_payment).await;

    app.assert_database_count("refunds", 0).await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_bought_chapter_closes_again_when_its_payment_is_given_back(app: Application) -> laravel::Result<()> {
    let (reader, chapters) = bought(false).await?;
    let _http = stripe();

    opens(&app, &reader, &chapters[1], "stories/chapters/Show").await;

    report(&app, "refund.created", refund("re_buy", "pi_buy", 1200, "succeeded")).await;

    opens(&app, &reader, &chapters[1], "stories/chapters/Locked").await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_bought_story_closes_again_when_its_payment_is_given_back(app: Application) -> laravel::Result<()> {
    let (reader, chapters) = bought(true).await?;
    let _http = stripe();

    report(&app, "refund.created", refund("re_buy", "pi_buy", 1200, "succeeded")).await;

    for chapter in &chapters {
        opens(&app, &reader, chapter, "stories/chapters/Locked").await;
    }
    app.get("/stories/the-lighthouse")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("bought", false);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn what_was_bought_stays_until_all_of_its_payment_is_given_back(app: Application) -> laravel::Result<()> {
    let (reader, chapters) = bought(false).await?;
    let _http = stripe();

    report(&app, "refund.created", refund("re_part", "pi_buy", 200, "succeeded")).await;

    opens(&app, &reader, &chapters[1], "stories/chapters/Show").await;

    report(&app, "refund.created", refund("re_rest", "pi_buy", 1000, "succeeded")).await;

    opens(&app, &reader, &chapters[1], "stories/chapters/Locked").await;

    Ok(())
}
