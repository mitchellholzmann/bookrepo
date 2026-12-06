use std::collections::BTreeMap;

use app::jobs::RecordPaidCheckout;
use app::mail::PaymentReceipt;
use app::models::{Donation, Payment, User, Writer};
use laravel::http::Method;
use laravel::http::client::{self, HttpFake};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;
use spatie_laravel_stripe_webhooks::webhook_client::WebhookCall;

fn taking_payments() -> Application {
    app::testing::configure()
        .with_envs([
            ("STRIPE_KEY", "pk_test_example"),
            ("STRIPE_SECRET", "sk_test_example"),
            ("CURRENCY", "eur"),
        ])
        .create()
}

async fn ada() -> laravel::Result<Writer> {
    create!(Writer::factory() { pen_name: "Ada Quill" }).await
}

/// The checkout `cs_test_gift` for a donation of 7.50 to a writer, as Stripe has it.
/// Nobody was logged in, and the giver filled in an email address at Stripe.
fn checkout(writer: &Writer, status: &str, payment_status: &str) -> Value {
    json!({
        "id": "cs_test_gift",
        "mode": "payment",
        "status": status,
        "payment_status": payment_status,
        "payment_intent": if status == "complete" { json!("pi_test_gift") } else { json!(null) },
        "amount_total": 750,
        "currency": "eur",
        "client_secret": "cs_secret_example",
        "customer": null,
        "customer_details": if status == "complete" { json!({ "email": "giver@example.com" }) } else { json!(null) },
        "subscription": null,
        "setup_intent": null,
        "metadata": {
            "purpose": "donation",
            "writer_id": writer.id.to_string(),
            "name": "Ben",
            "message": "Thank you for the last chapter.",
        },
    })
}

/// Stripe, knowing the checkout `cs_test_gift` as given.
fn stripe(checkout: Value) -> HttpFake {
    client::fake()
        .with("api.stripe.com/v1/checkout/sessions/cs_test_gift*", checkout)
        .prevent_stray_requests()
}

/// Stripe, ready to start the checkout `cs_test_gift`.
fn stripe_starting_a_checkout() -> HttpFake {
    client::fake()
        .with(
            "api.stripe.com/v1/checkout/sessions",
            json!({
                "id": "cs_test_gift",
                "mode": "payment",
                "status": "open",
                "client_secret": "cs_secret_example",
                "customer": null,
                "subscription": null,
                "setup_intent": null,
            }),
        )
        .prevent_stray_requests()
}

/// Stripe reports something about a checkout.
async fn report(app: &Application, kind: &str, checkout: Value) {
    let moment = laravel::now().timestamp().to_string();

    app.job(RecordPaidCheckout {
        webhook_call: WebhookCall {
            id: 1,
            name: "stripe".into(),
            url: "http://localhost/api/stripe/webhook".into(),
            headers: BTreeMap::new(),
            payload: json!({ "id": "evt_test", "type": kind, "data": { "object": checkout } }),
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
async fn anyone_can_open_the_form_to_give_a_writer_money(app: Application) -> laravel::Result<()> {
    ada().await?;
    let reader = User::factory().create().await?;

    app.get("/writers/ada-quill/donations/create")
        .await
        .assert_ok()
        .assert_inertia()
        .component("writers/donations/Create")
        .equals("writer.pen_name", "Ada Quill")
        .equals("writer.slug", "ada-quill")
        .equals("currency", "eur")
        .equals("suggestions", json!([500, 1000, 2500]))
        .equals("guest", true);
    app.get("/writers/ada-quill/donations/create")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("guest", false);

    app.get("/writers/ada-quill")
        .await
        .assert_inertia()
        .equals("donations", true);

    Ok(())
}

#[laravel::test]
async fn nobody_can_give_while_the_site_takes_no_payments(app: Application) -> laravel::Result<()> {
    ada().await?;

    app.get("/writers/ada-quill")
        .await
        .assert_inertia()
        .equals("donations", false);
    app.get("/writers/ada-quill/donations/create").await.assert_not_found();
    app.post("/writers/ada-quill/donations")
        .form([("amount", "5")])
        .await
        .assert_not_found();
    app.get("/writers/ada-quill/donations/cs_test_gift")
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn someone_without_an_account_starts_a_donation(app: Application) -> laravel::Result<()> {
    let writer_id = ada().await?.id.to_string();
    let http = stripe_starting_a_checkout();

    app.post("/writers/ada-quill/donations")
        .form([
            ("amount", "7,50"),
            ("name", " Ben "),
            ("message", "Thank you for the last chapter."),
        ])
        .await
        .assert_redirect_to("/writers/ada-quill/donations/cs_test_gift");

    http.assert_sent(|request| {
        let data = request.data();

        request.method() == Method::POST
            && request.url().ends_with("/v1/checkout/sessions")
            && data["mode"] == "payment"
            && data["ui_mode"] == "embedded_page"
            && data["submit_type"] == "donate"
            && data["adaptive_pricing[enabled]"] == "false"
            && data["line_items[0][quantity]"] == "1"
            && data["line_items[0][price_data][currency]"] == "eur"
            && data["line_items[0][price_data][unit_amount]"] == "750"
            && data["line_items[0][price_data][product_data][name]"] == "Donation to Ada Quill"
            && data["metadata[purpose]"] == "donation"
            && data["metadata[writer_id]"] == writer_id
            && data["metadata[name]"] == "Ben"
            && data["metadata[message]"] == "Thank you for the last chapter."
            && data.get("metadata[user_id]").is_none()
            && data.get("customer").is_none()
            && data.get("customer_email").is_none()
            && data["return_url"]
                .as_str()
                .is_some_and(|url| url.ends_with("/writers/ada-quill/donations/{CHECKOUT_SESSION_ID}"))
    });

    // Nothing is kept until the money is paid.
    app.assert_database_empty("donations").await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_reader_who_is_logged_in_gives_under_their_own_name(app: Application) -> laravel::Result<()> {
    ada().await?;
    let reader = create!(User::factory() { name: "Ben Reader" }).await?;
    let reader_id = reader.id.to_string();
    let known_at_stripe = create!(User::factory() { stripe_customer_id: Some("cus_ben".to_string()) }).await?;
    let http = stripe_starting_a_checkout();

    app.post("/writers/ada-quill/donations")
        .acting_as(&reader)
        .form([("amount", "25"), ("name", "Someone else"), ("message", "  ")])
        .await
        .assert_redirect_to("/writers/ada-quill/donations/cs_test_gift");

    http.assert_sent(|request| {
        let data = request.data();

        data["line_items[0][price_data][unit_amount]"] == "2500"
            && data["metadata[user_id]"] == reader_id
            && data["metadata[name]"] == "Ben Reader"
            && data["customer_email"] == reader.email
            && data.get("customer").is_none()
            && data.get("metadata[message]").is_none()
    });

    app.post("/writers/ada-quill/donations")
        .acting_as(&known_at_stripe)
        .form([("amount", "5")])
        .await
        .assert_redirect();

    http.assert_sent(|request| {
        let data = request.data();

        data["customer"] == "cus_ben" && data.get("customer_email").is_none()
    });

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn an_amount_or_a_message_that_does_not_fit_is_refused(app: Application) -> laravel::Result<()> {
    ada().await?;
    let http = client::fake().prevent_stray_requests();

    for amount in ["", "0.99", "10000", "five", "7.505"] {
        app.post("/writers/ada-quill/donations")
            .form([("amount", amount)])
            .await
            .assert_invalid(&["amount"]);
    }

    // The form takes a handful of tries a minute.
    app.travel(1.minutes());

    app.post("/writers/ada-quill/donations")
        .form([("amount", "5".to_string()), ("message", "a".repeat(501))])
        .await
        .assert_invalid(&["message"]);
    app.post("/writers/ada-quill/donations")
        .form([("amount", "5".to_string()), ("name", "a".repeat(101))])
        .await
        .assert_invalid(&["name"]);

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn the_smallest_and_the_largest_amount_are_taken(app: Application) -> laravel::Result<()> {
    ada().await?;
    let http = stripe_starting_a_checkout();

    for amount in ["1", "9999.99"] {
        app.post("/writers/ada-quill/donations")
            .form([("amount", amount)])
            .await
            .assert_redirect_to("/writers/ada-quill/donations/cs_test_gift");
    }

    http.assert_sent(|request| request.data()["line_items[0][price_data][unit_amount]"] == "100");
    http.assert_sent(|request| request.data()["line_items[0][price_data][unit_amount]"] == "999999");

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn the_giver_pays_in_a_form_of_stripe_inside_the_site(app: Application) -> laravel::Result<()> {
    let writer = ada().await?;
    let _http = stripe(checkout(&writer, "open", "unpaid"));

    app.get("/writers/ada-quill/donations/cs_test_gift")
        .await
        .assert_ok()
        .assert_inertia()
        .component("writers/donations/Show")
        .equals("writer.pen_name", "Ada Quill")
        .equals("amount", 750)
        .equals("currency", "eur")
        .equals("stripe_key", "pk_test_example")
        .equals("client_secret", "cs_secret_example");

    app.assert_database_empty("donations").await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_paid_donation_is_kept_once_when_the_giver_comes_back(app: Application) -> laravel::Result<()> {
    let writer = ada().await?;
    let _http = stripe(checkout(&writer, "complete", "paid"));
    let mail = mail::fake();

    for _ in 0..2 {
        app.get("/writers/ada-quill/donations/cs_test_gift")
            .await
            .assert_redirect_to("/writers/ada-quill")
            .assert_session_has(
                "status",
                "Thank you! Your donation of EUR 7.50 to Ada Quill came through.",
            );
    }

    let donation = Donation::query().first_or_fail().await?;

    assert_eq!(donation.writer_id, writer.id);
    assert_eq!(donation.user_id, None);
    assert_eq!(donation.name.as_deref(), Some("Ben"));
    assert_eq!(donation.email, "giver@example.com");
    assert_eq!(donation.message.as_deref(), Some("Thank you for the last chapter."));
    assert_eq!(donation.stripe_checkout_session_id, "cs_test_gift");

    let payment = Payment::query().first_or_fail().await?;

    assert_eq!(payment.donation_id, Some(donation.id));
    assert_eq!(payment.writer_id, writer.id);
    assert_eq!(payment.user_id, None);
    assert_eq!(payment.membership_id, None);
    assert_eq!(payment.amount, 750);
    assert_eq!(payment.currency, "eur");
    assert_eq!(payment.stripe_payment_intent_id.as_deref(), Some("pi_test_gift"));
    assert_eq!(payment.stripe_invoice_id, None);

    app.assert_database_count("donations", 1).await;
    app.assert_database_count("payments", 1).await;
    mail.assert_queued_times::<PaymentReceipt>(1);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_donation_of_a_reader_is_kept_with_their_account(app: Application) -> laravel::Result<()> {
    let writer = ada().await?;
    let reader = User::factory().create().await?;
    let mut checkout = checkout(&writer, "complete", "paid");
    checkout["metadata"]["user_id"] = json!(reader.id.to_string());
    // The address Stripe has for the reader can be an older one.
    checkout["customer_details"] = json!({ "email": "older@example.com" });
    let _http = stripe(checkout);

    app.get("/writers/ada-quill/donations/cs_test_gift")
        .await
        .assert_redirect_to("/writers/ada-quill");

    let donation = Donation::query().first_or_fail().await?;

    assert_eq!(donation.user_id, Some(reader.id));
    assert_eq!(donation.email, reader.email);
    app.assert_database_has("payments", json!({ "donation_id": donation.id, "user_id": reader.id }))
        .await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_donation_the_bank_has_not_paid_yet_is_not_kept(app: Application) -> laravel::Result<()> {
    let writer = ada().await?;
    let _http = stripe(checkout(&writer, "complete", "unpaid"));
    let mail = mail::fake();

    app.get("/writers/ada-quill/donations/cs_test_gift")
        .await
        .assert_redirect_to("/writers/ada-quill")
        .assert_session_has(
            "status",
            "Thank you! Your donation of EUR 7.50 to Ada Quill is on its way. It can take a few days before the bank has paid it.",
        );

    app.assert_database_empty("donations").await;
    app.assert_database_empty("payments").await;
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_checkout_that_ran_out_of_time_leads_back_to_the_form(app: Application) -> laravel::Result<()> {
    let writer = ada().await?;
    let _http = stripe(checkout(&writer, "expired", "unpaid"));

    app.get("/writers/ada-quill/donations/cs_test_gift")
        .await
        .assert_redirect_to("/writers/ada-quill/donations/create");

    app.assert_database_empty("donations").await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn only_a_donation_to_this_writer_can_be_paid_on_the_page(app: Application) -> laravel::Result<()> {
    let writer = ada().await?;
    create!(Writer::factory() { pen_name: "Cy Marlow" }).await?;
    let mut for_a_membership = checkout(&writer, "complete", "paid");
    for_a_membership["mode"] = json!("subscription");
    let mut for_something_else = checkout(&writer, "complete", "paid");
    for_something_else["metadata"] = json!({});

    {
        let _http = stripe(checkout(&writer, "complete", "paid"));

        app.get("/writers/cy-marlow/donations/cs_test_gift")
            .await
            .assert_not_found();
    }

    for other in [for_a_membership, for_something_else] {
        let _http = stripe(other);

        app.get("/writers/ada-quill/donations/cs_test_gift")
            .await
            .assert_not_found();
    }

    let http = client::fake()
        .with(
            "api.stripe.com/v1/checkout/sessions/cs_test_gone*",
            client::response().status(404),
        )
        .prevent_stray_requests();

    app.get("/writers/ada-quill/donations/cs_test_gone")
        .await
        .assert_not_found();
    app.get("/writers/ada-quill/donations/not-a-checkout")
        .await
        .assert_not_found();

    assert_eq!(http.sent().len(), 1);
    app.assert_database_empty("donations").await;

    Ok(())
}

#[laravel::test]
async fn a_donation_that_stripe_reports_as_paid_is_kept_once(app: Application) -> laravel::Result<()> {
    let writer = ada().await?;
    let mail = mail::fake();

    report(
        &app,
        "checkout.session.completed",
        checkout(&writer, "complete", "unpaid"),
    )
    .await;

    app.assert_database_empty("donations").await;

    report(
        &app,
        "checkout.session.async_payment_succeeded",
        checkout(&writer, "complete", "paid"),
    )
    .await;
    report(
        &app,
        "checkout.session.completed",
        checkout(&writer, "complete", "paid"),
    )
    .await;

    app.assert_database_count("donations", 1).await;
    app.assert_database_count("payments", 1).await;
    app.assert_database_has(
        "payments",
        json!({ "writer_id": writer.id, "amount": 750, "stripe_payment_intent_id": "pi_test_gift" }),
    )
    .await;
    mail.assert_queued_times::<PaymentReceipt>(1);

    Ok(())
}

#[laravel::test]
async fn other_checkouts_that_stripe_reports_are_left_alone(app: Application) -> laravel::Result<()> {
    let writer = ada().await?;
    let mut of_a_writer_who_is_gone = checkout(&writer, "complete", "paid");
    of_a_writer_who_is_gone["metadata"]["writer_id"] = json!("999999");
    let mut without_a_purpose = checkout(&writer, "complete", "paid");
    without_a_purpose["metadata"] = json!({});
    // In an event the subscription is an id, not the whole subscription.
    let for_a_membership = json!({ "id": "cs_test_member", "mode": "subscription", "subscription": "sub_test" });

    for other in [of_a_writer_who_is_gone, without_a_purpose, for_a_membership] {
        report(&app, "checkout.session.completed", other).await;
    }

    app.assert_database_empty("donations").await;
    app.assert_database_empty("payments").await;

    Ok(())
}

#[laravel::test]
async fn the_giver_gets_a_receipt_by_email(app: Application) -> laravel::Result<()> {
    let writer = ada().await?;
    let mail = mail::fake();

    report(
        &app,
        "checkout.session.completed",
        checkout(&writer, "complete", "paid"),
    )
    .await;

    let payment = Payment::query().first_or_fail().await?;
    let receipt = format!("/receipts/{}?signature=", payment.id);

    mail.assert_queued_where::<PaymentReceipt>(|queued| {
        queued.has_to("giver@example.com")
            && queued.subject() == "Your receipt for EUR 7.50 to Ada Quill"
            && queued.html().is_some_and(|html| {
                html.contains("Your donation to Ada Quill came through.")
                    && html.contains("Donation to Ada Quill")
                    && html.contains(&receipt)
                    // The giver has no account, so there is no page with payments to point to.
                    && !html.contains("/payments")
                    && !html.contains("Thank you for the last chapter.")
            })
    });

    Ok(())
}

#[laravel::test]
async fn a_reader_who_gave_is_pointed_to_the_page_with_their_payments(app: Application) -> laravel::Result<()> {
    let writer = ada().await?;
    let reader = User::factory().create().await?;
    let mut checkout = checkout(&writer, "complete", "paid");
    checkout["metadata"]["user_id"] = json!(reader.id.to_string());
    checkout["customer_details"] = json!({ "email": reader.email });
    let mail = mail::fake();

    report(&app, "checkout.session.completed", checkout).await;

    mail.assert_queued_where::<PaymentReceipt>(|queued| {
        queued.has_to(&reader.email) && queued.html().is_some_and(|html| html.contains("/payments\""))
    });

    Ok(())
}
