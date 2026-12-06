use app::mail::PaymentRefunded;
use app::models::{Chapter, Donation, Membership, Payment, Purchase, Refund, Role, Story, Tier, User, Writer};
use laravel::http::Method;
use laravel::http::client::{self, HttpFake, Request};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;
use spatie_permission::HasRoles;

const REFUNDED: &str = "The payment is refunded. Whoever paid it gets an email about it.";

fn taking_payments() -> Application {
    app::testing::configure()
        .with_envs([("STRIPE_KEY", "pk_test_example"), ("STRIPE_SECRET", "sk_test_example")])
        .create()
}

/// Ada Quill, who writes here, and her account.
async fn ada() -> laravel::Result<(User, Writer)> {
    let user = User::factory().create().await?;
    user.assign_role(Role::Writer).await?;

    let writer = create!(Writer::factory() { user: &user, pen_name: "Ada Quill" }).await?;

    Ok((user, writer))
}

async fn admin() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    user.assign_role(Role::Admin).await?;

    Ok(user)
}

/// A donation of 7.50 to a writer by someone without an account. Stripe knows its payment as `pi_gift`.
async fn donation(writer: &Writer) -> laravel::Result<Payment> {
    let donation = create!(Donation::factory() { writer: writer, name: Some("A friend".to_string()) }).await?;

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

/// The chapter The Lamp of a story of a writer, bought by Ben for 1.50. Stripe knows the payment as `pi_buy`.
async fn bought_chapter(writer: &Writer) -> laravel::Result<(Payment, Purchase)> {
    let ben = create!(User::factory() { name: "Ben" }).await?;
    let story = create!(Story::factory() { writer: writer, title: "The Lighthouse" }).await?;
    let chapter = create!(Chapter::factory() { story: &story, title: "The Lamp" }).await?;
    let purchase = create!(Purchase::factory() { user: &ben, story: &story, chapter_id: Some(chapter.id) }).await?;
    let payment = create!(Payment {
        user_id: Some(ben.id),
        writer_id: writer.id,
        purchase_id: Some(purchase.id),
        amount: 150_u32,
        currency: "eur",
        stripe_payment_intent_id: Some("pi_buy".to_string()),
        paid_at: laravel::now().minus(1.day()).timestamp(),
        ..
    })
    .await?;

    Ok((payment, purchase))
}

/// Ben has the tier Patron of a writer as `sub_ben` and paid for two months of it.
/// Gives the payment for the first month and the one for the month that runs now.
async fn two_months(writer: &Writer) -> laravel::Result<(Membership, Payment, Payment)> {
    let ben = create!(User::factory() { name: "Ben" }).await?;
    let tier = create!(Tier::factory() { writer: writer, name: "Patron" }).await?;
    let membership = create!(Membership::factory() {
        user: &ben,
        tier: &tier,
        stripe_subscription_id: "sub_ben",
    })
    .await?;
    let month = async |invoice: &str, days_ago: i64| {
        create!(Payment::factory() {
            user: &ben,
            writer: writer,
            membership: &membership,
            stripe_invoice_id: invoice,
            paid_at: laravel::now().minus(days_ago.days()).timestamp(),
        })
        .await
    };
    let first = month("in_first", 32).await?;
    let newest = month("in_newest", 2).await?;

    Ok((membership, first, newest))
}

/// A refund as Stripe gives it.
fn refund(id: &str, payment_intent: &str, amount: u32, status: &str) -> Value {
    json!({
        "id": id,
        "object": "refund",
        "amount": amount,
        "charge": "ch_test",
        "created": laravel::now().timestamp().as_second(),
        "currency": "eur",
        "metadata": {},
        "payment_intent": payment_intent,
        "reason": null,
        "status": status,
    })
}

/// Stripe, answering a new refund with `given`, or refusing it when there is none.
/// `had` are the refunds it already has.
fn stripe(given: Option<Value>, had: Vec<Value>) -> HttpFake {
    let refunds = move |request: &Request| match (request.method() == Method::POST, &given) {
        (true, Some(refund)) => client::response().json(refund.clone()),
        (true, None) => client::response()
            .status(400)
            .json(json!({ "error": { "type": "invalid_request_error", "code": "charge_already_refunded" } })),
        (false, _) => client::response().json(json!({ "object": "list", "has_more": false, "data": had.clone() })),
    };

    client::fake()
        .with("api.stripe.com/v1/refunds*", refunds)
        .prevent_stray_requests()
}

fn asked_for_a_refund(http: &HttpFake) -> usize {
    http.sent()
        .iter()
        .filter(|request| request.method() == Method::POST && request.url().ends_with("/v1/refunds"))
        .count()
}

#[laravel::test(app = taking_payments)]
async fn a_writer_gives_back_what_a_reader_paid_for_a_chapter(app: Application) -> laravel::Result<()> {
    let (user, writer) = ada().await?;
    let (payment, mut purchase) = bought_chapter(&writer).await?;
    let http = stripe(Some(refund("re_new", "pi_buy", 150, "succeeded")), vec![]);
    let mail = mail::fake();
    let by = user.id.to_string();

    app.post(format!("/payments/{}/refund", payment.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/writing/payments")
        .assert_session_has("status", REFUNDED);

    http.assert_sent(|request| {
        let data = request.data();

        request.method() == Method::POST
            && request.url().ends_with("/v1/refunds")
            && data["payment_intent"] == "pi_buy"
            && data["metadata[user_id]"] == by.as_str()
            && data.get("amount").is_none()
    });
    app.assert_database_has(
        "refunds",
        json!({ "payment_id": payment.id, "amount": 150, "currency": "eur", "stripe_refund_id": "re_new" }),
    )
    .await;

    purchase.refresh().await?;
    assert!(purchase.refunded_at.is_some());
    mail.assert_queued_times::<PaymentRefunded>(1);

    app.get("/writing/payments")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("payments.data.0.refunded", 150);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn an_admin_gives_back_the_month_a_membership_is_in_and_the_membership_ends(
    app: Application,
) -> laravel::Result<()> {
    let (_, writer) = ada().await?;
    let (mut membership, _, newest) = two_months(&writer).await?;
    let admin = admin().await?;
    let now = laravel::now().timestamp().as_second();
    let http = client::fake()
        .with(
            "api.stripe.com/v1/invoice_payments*in_newest*",
            json!({ "object": "list", "has_more": false, "data": [{
                "id": "inpay_test",
                "invoice": "in_newest",
                "payment": { "type": "payment_intent", "payment_intent": "pi_newest" },
                "status": "paid",
            }] }),
        )
        .with(
            "api.stripe.com/v1/refunds",
            refund("re_month", "pi_newest", 500, "succeeded"),
        )
        .with(
            "api.stripe.com/v1/subscriptions/sub_ben",
            json!({
                "id": "sub_ben",
                "status": "canceled",
                "cancel_at_period_end": false,
                "ended_at": now,
                "metadata": { "user_id": membership.user_id.to_string(), "tier_id": membership.tier_id.to_string() },
                "items": { "data": [{
                    "id": "si_ben",
                    "current_period_start": now - 2 * 86_400,
                    "current_period_end": now + 28 * 86_400,
                    "price": { "unit_amount": 500, "currency": "usd" },
                }] },
            }),
        )
        .prevent_stray_requests();

    app.post(format!("/payments/{}/refund", newest.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/payments")
        .assert_session_has("status", REFUNDED);

    http.assert_sent(|request| {
        request.url().ends_with("/v1/refunds") && request.data()["payment_intent"] == "pi_newest"
    });
    http.assert_sent(|request| {
        request.method() == Method::DELETE && request.url().ends_with("/v1/subscriptions/sub_ben")
    });
    app.assert_database_has(
        "refunds",
        json!({ "payment_id": newest.id, "stripe_refund_id": "re_month" }),
    )
    .await;

    membership.refresh().await?;
    assert!(!membership.runs());

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn the_page_before_a_refund_says_what_goes_back_and_what_ends_with_it(app: Application) -> laravel::Result<()> {
    let (user, writer) = ada().await?;
    let (_, first, newest) = two_months(&writer).await?;
    let (bought, _) = bought_chapter(&writer).await?;
    let admin = admin().await?;
    let http = client::fake().prevent_stray_requests();

    app.get(format!("/payments/{}/refund/create", newest.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("payments/refund/Create")
        .equals("payment.id", newest.id)
        .equals("payment.amount", 500)
        .equals("payment.reader", "Ben")
        .equals("payment.tier", "Patron")
        .equals("payment.writer", "Ada Quill")
        .equals("payment.refunded", json!(null))
        .equals("ends_membership", true)
        .equals("yours", false);
    app.get(format!("/payments/{}/refund/create", first.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("ends_membership", false)
        .equals("yours", true);
    app.get(format!("/payments/{}/refund/create", bought.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("payment.story", "The Lighthouse")
        .equals("payment.chapter", "The Lamp")
        .equals("ends_membership", false);

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn only_an_admin_or_the_writer_it_was_for_gives_a_payment_back(app: Application) -> laravel::Result<()> {
    let (_, writer) = ada().await?;
    let (payment, purchase) = bought_chapter(&writer).await?;
    let buyer = User::query().find_or_fail(purchase.user_id).await?;
    let another_writer = User::factory().create().await?;
    another_writer.assign_role(Role::Writer).await?;
    create!(Writer::factory() { user: &another_writer, pen_name: "Cy Marlow" }).await?;
    let http = client::fake().prevent_stray_requests();

    let page = format!("/payments/{}/refund/create", payment.id);
    let refund = format!("/payments/{}/refund", payment.id);

    app.get(&page).await.assert_redirect_to("/login");
    app.post(&refund).await.assert_redirect_to("/login");

    for user in [&buyer, &another_writer] {
        app.get(&page).acting_as(user).await.assert_forbidden();
        app.post(&refund).acting_as(user).await.assert_forbidden();
    }

    http.assert_nothing_sent();
    assert_eq!(Refund::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_refund_that_was_given_at_stripe_before_is_taken_over(app: Application) -> laravel::Result<()> {
    let (user, writer) = ada().await?;
    let payment = donation(&writer).await?;
    let http = stripe(None, vec![refund("re_before", "pi_gift", 750, "succeeded")]);

    app.post(format!("/payments/{}/refund", payment.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/writing/payments")
        .assert_session_has("status", REFUNDED);

    assert_eq!(asked_for_a_refund(&http), 1);
    app.assert_database_has(
        "refunds",
        json!({ "payment_id": payment.id, "amount": 750, "stripe_refund_id": "re_before" }),
    )
    .await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_writer_hears_when_stripe_does_not_give_the_money_back(app: Application) -> laravel::Result<()> {
    let (user, writer) = ada().await?;
    let payment = donation(&writer).await?;
    let (_, first, _) = two_months(&writer).await?;

    {
        let _refuses = stripe(None, vec![]);

        app.post(format!("/payments/{}/refund", payment.id))
            .acting_as(&user)
            .await
            .assert_invalid(&["payment"]);
    }
    {
        let _fails = stripe(Some(refund("re_failed", "pi_gift", 750, "failed")), vec![]);

        app.post(format!("/payments/{}/refund", payment.id))
            .acting_as(&user)
            .await
            .assert_invalid(&["payment"]);
    }
    {
        let knows_no_payment = client::fake()
            .with(
                "api.stripe.com/v1/invoice_payments*",
                json!({ "object": "list", "has_more": false, "data": [] }),
            )
            .prevent_stray_requests();

        app.post(format!("/payments/{}/refund", first.id))
            .acting_as(&user)
            .await
            .assert_invalid(&["payment"]);

        assert_eq!(asked_for_a_refund(&knows_no_payment), 0);
    }

    assert_eq!(Refund::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_payment_that_went_back_is_not_refunded_again(app: Application) -> laravel::Result<()> {
    let (user, writer) = ada().await?;
    let payment = donation(&writer).await?;
    create!(Refund::factory() { payment: &payment, amount: 750_u32, currency: "eur" }).await?;
    let http = client::fake().prevent_stray_requests();

    app.get(format!("/payments/{}/refund/create", payment.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/writing/payments")
        .assert_session_has("status", "That payment was refunded before.");
    app.post(format!("/payments/{}/refund", payment.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/writing/payments")
        .assert_session_has("status", "That payment was refunded before.");

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn what_is_left_of_a_payment_goes_back_after_a_part_went_before(app: Application) -> laravel::Result<()> {
    let (user, writer) = ada().await?;
    let payment = donation(&writer).await?;
    create!(Refund::factory() { payment: &payment, amount: 200_u32, currency: "eur" }).await?;
    let _http = stripe(Some(refund("re_rest", "pi_gift", 550, "succeeded")), vec![]);

    app.get(format!("/payments/{}/refund/create", payment.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("payment.amount", 750)
        .equals("payment.refunded", 200)
        .equals("payment.giver", "A friend");
    app.post(format!("/payments/{}/refund", payment.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/writing/payments")
        .assert_session_has("status", REFUNDED);

    assert_eq!(payment.refunded().await?, 750);

    Ok(())
}
