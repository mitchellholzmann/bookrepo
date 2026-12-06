use app::models::{Membership, Tier, User, Writer};
use laravel::http::Method;
use laravel::http::client::{self, HttpFake, Request};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

fn taking_payments() -> Application {
    app::testing::configure()
        .with_envs([
            ("STRIPE_KEY", "pk_test_example"),
            ("STRIPE_SECRET", "sk_test_example"),
            ("CURRENCY", "eur"),
        ])
        .create()
}

/// Ben, who is the customer `cus_ben` at Stripe and pays for a tier of Ada Quill as `sub_ben`.
async fn member(status: &str) -> laravel::Result<(User, Tier, Membership)> {
    let ben = create!(User::factory() { stripe_customer_id: Some("cus_ben".to_string()) }).await?;
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let tier = create!(Tier::factory() { writer: &writer, name: "Patron" }).await?;
    let membership = create!(Membership::factory() {
        user: &ben,
        tier: &tier,
        stripe_subscription_id: "sub_ben",
        status: status,
    })
    .await?;

    Ok((ben, tier, membership))
}

fn subscription(ben: &User, tier: &Tier, status: &str) -> Value {
    let now = laravel::now().timestamp().as_second();

    json!({
        "id": "sub_ben",
        "status": status,
        "cancel_at_period_end": false,
        "ended_at": null,
        "latest_invoice": "in_open",
        "metadata": { "user_id": ben.id.to_string(), "tier_id": tier.id.to_string() },
        "items": { "data": [{
            "id": "si_ben",
            "current_period_start": now,
            "current_period_end": now + 30 * 86_400,
            "price": { "unit_amount": 500, "currency": "usd" },
        }] },
    })
}

fn card(id: &str, brand: &str, last4: &str) -> Value {
    json!({
        "id": id,
        "type": "card",
        "card": { "brand": brand, "last4": last4, "exp_month": 4, "exp_year": 2030 },
    })
}

/// The checkout `cs_test_card` of Ben, in which the card `pm_new` was saved or not yet.
fn checkout(finished: bool) -> Value {
    json!({
        "id": "cs_test_example",
        "mode": "setup",
        "status": if finished { "complete" } else { "open" },
        "client_secret": null,
        "customer": "cus_ben",
        "subscription": null,
        "setup_intent": {
            "status": if finished { "succeeded" } else { "requires_payment_method" },
            "payment_method": if finished { json!("pm_new") } else { json!(null) },
        },
    })
}

/// Stripe as it answers around a new way to pay. `behind` is the membership as Stripe has it
/// before and after its open invoice is paid, and `pays` says whether that payment comes through.
fn stripe(checkout: Value, behind: Option<(Value, Value)>, pays: bool) -> HttpFake {
    let subscriptions = move |request: &Request| match (&behind, request.method() == Method::GET) {
        (Some((_, after)), true) => client::response().json(after.clone()),
        (Some((before, _)), false) => client::response().json(before.clone()),
        (None, _) => client::response().status(404),
    };

    client::fake()
        .with("api.stripe.com/v1/checkout/sessions/cs_test_card*", checkout)
        .with(
            "api.stripe.com/v1/customers/cus_ben/payment_methods*",
            json!({ "data": [card("pm_old", "visa", "4242"), card("pm_new", "mastercard", "4444")] }),
        )
        .with("api.stripe.com/v1/customers/cus_ben", json!({ "id": "cus_ben" }))
        .with("api.stripe.com/v1/subscriptions/sub_ben", subscriptions)
        .with(
            "api.stripe.com/v1/invoices/in_open/pay",
            if pays {
                client::response().json(json!({ "status": "paid" }))
            } else {
                client::response()
                    .status(402)
                    .json(json!({ "error": { "type": "card_error", "code": "card_declined" } }))
            },
        )
        .with(
            "api.stripe.com/v1/payment_methods/pm_old/detach",
            json!({ "id": "pm_old" }),
        )
        .prevent_stray_requests()
}

fn sent(http: &HttpFake, method: Method, path: &str) -> usize {
    http.sent()
        .iter()
        .filter(|request| {
            request.method() == method && request.url().split('?').next().unwrap_or_default().ends_with(path)
        })
        .count()
}

#[laravel::test(app = taking_payments)]
async fn a_member_opens_the_form_for_a_new_payment_method(app: Application) -> laravel::Result<()> {
    let (ben, _, _) = member("active").await?;
    let http = client::fake()
        .with(
            "api.stripe.com/v1/customers/cus_ben/payment_methods*",
            json!({ "data": [card("pm_old", "visa", "4242"), { "id": "pm_link", "type": "link" }] }),
        )
        .with(
            "api.stripe.com/v1/checkout/sessions",
            json!({ "id": "cs_test_card", "client_secret": "cs_secret_example", "setup_intent": "seti_test" }),
        )
        .prevent_stray_requests();

    app.get("/payment-method/edit")
        .acting_as(&ben)
        .await
        .assert_ok()
        .assert_inertia()
        .component("payment-method/Edit")
        .equals("stripe_key", "pk_test_example")
        .equals("client_secret", "cs_secret_example")
        .has_count("payment_methods", 2)
        .equals("payment_methods.0.kind", "card")
        .equals("payment_methods.0.card.brand", "visa")
        .equals("payment_methods.0.card.last4", "4242")
        .equals("payment_methods.0.card.exp_year", 2030)
        .equals("payment_methods.1.kind", "link")
        .equals("payment_methods.1.card", json!(null));

    http.assert_sent(|request| {
        let data = request.data();

        request.method() == Method::POST
            && request.url().ends_with("/v1/checkout/sessions")
            && data["mode"] == "setup"
            && data["ui_mode"] == "embedded_page"
            && data["customer"] == "cus_ben"
            && data["currency"] == "eur"
            && data["return_url"]
                .as_str()
                .is_some_and(|url| url.ends_with("/payment-method?session_id={CHECKOUT_SESSION_ID}"))
    });

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn the_form_is_for_readers_who_pay_for_a_membership(app: Application) -> laravel::Result<()> {
    let (who_stopped, _, _) = member("canceled").await?;
    let who_never_paid = User::factory().create().await?;
    let http = client::fake().prevent_stray_requests();

    app.get("/payment-method/edit").await.assert_redirect_to("/login");

    for reader in [&who_stopped, &who_never_paid] {
        app.get("/payment-method/edit")
            .acting_as(reader)
            .await
            .assert_not_found();
    }

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn there_is_no_form_while_the_site_takes_no_payments(app: Application) -> laravel::Result<()> {
    let (ben, _, _) = member("active").await?;

    app.get("/payment-method/edit").acting_as(&ben).await.assert_not_found();

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_new_payment_method_replaces_the_old_one_for_every_membership(app: Application) -> laravel::Result<()> {
    let (ben, tier, _) = member("active").await?;
    create!(Membership::factory() {
        user: &ben,
        tier: &tier,
        stripe_subscription_id: "sub_ended",
        status: "canceled",
    })
    .await?;
    let http = stripe(
        checkout(true),
        Some((subscription(&ben, &tier, "active"), subscription(&ben, &tier, "active"))),
        true,
    );

    app.get("/payment-method?session_id=cs_test_card")
        .acting_as(&ben)
        .await
        .assert_redirect_to("/support")
        .assert_session_has(
            "status",
            "Your new payment method is saved. Your memberships are paid with it from now on.",
        );

    http.assert_sent(|request| {
        request.url().ends_with("/v1/customers/cus_ben")
            && request.data()["invoice_settings[default_payment_method]"] == "pm_new"
    });
    http.assert_sent(|request| {
        request.url().ends_with("/v1/subscriptions/sub_ben") && request.data()["default_payment_method"] == "pm_new"
    });
    assert_eq!(sent(&http, Method::POST, "/v1/payment_methods/pm_old/detach"), 1);
    assert_eq!(sent(&http, Method::POST, "/v1/invoices/in_open/pay"), 0);
    http.assert_not_sent(|request| request.url().contains("sub_ended") || request.url().contains("pm_new/detach"));

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_payment_that_failed_before_is_tried_again_with_the_new_payment_method(
    app: Application,
) -> laravel::Result<()> {
    let (ben, tier, mut membership) = member("past_due").await?;
    let http = stripe(
        checkout(true),
        Some((
            subscription(&ben, &tier, "past_due"),
            subscription(&ben, &tier, "active"),
        )),
        true,
    );

    app.get("/payment-method?session_id=cs_test_card")
        .acting_as(&ben)
        .await
        .assert_redirect_to("/support")
        .assert_session_has(
            "status",
            "Your new payment method is saved. Your memberships are paid with it from now on.",
        );

    assert_eq!(sent(&http, Method::POST, "/v1/invoices/in_open/pay"), 1);

    membership.refresh().await?;
    assert_eq!(membership.status, "active");

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_member_hears_when_the_open_payment_is_refused_again(app: Application) -> laravel::Result<()> {
    let (ben, tier, mut membership) = member("past_due").await?;
    let http = stripe(
        checkout(true),
        Some((
            subscription(&ben, &tier, "past_due"),
            subscription(&ben, &tier, "past_due"),
        )),
        false,
    );

    app.get("/payment-method?session_id=cs_test_card")
        .acting_as(&ben)
        .await
        .assert_redirect_to("/support")
        .assert_session_has(
            "status",
            "Your new payment method is saved, but the payment that was still open did not come through with it.",
        );

    assert_eq!(sent(&http, Method::GET, "/v1/subscriptions/sub_ben"), 0);
    assert_eq!(sent(&http, Method::POST, "/v1/payment_methods/pm_old/detach"), 1);

    membership.refresh().await?;
    assert_eq!(membership.status, "past_due");

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn an_old_link_back_from_stripe_changes_nothing(app: Application) -> laravel::Result<()> {
    let (ben, _, _) = member("active").await?;
    let http = client::fake()
        .with("api.stripe.com/v1/checkout/sessions/cs_test_card*", checkout(true))
        .with(
            "api.stripe.com/v1/customers/cus_ben/payment_methods*",
            json!({ "data": [card("pm_newer", "visa", "1881")] }),
        )
        .prevent_stray_requests();

    app.get("/payment-method?session_id=cs_test_card")
        .acting_as(&ben)
        .await
        .assert_redirect_to("/payment-method/edit");

    http.assert_not_sent(|request| request.method() == Method::POST);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_form_that_is_not_finished_or_not_the_members_own_changes_nothing(app: Application) -> laravel::Result<()> {
    let (ben, _, _) = member("active").await?;
    let someone_else = create!(User::factory() { stripe_customer_id: Some("cus_other".to_string()) }).await?;
    let http = stripe(checkout(false), None, true);

    app.get("/payment-method?session_id=cs_test_card")
        .acting_as(&ben)
        .await
        .assert_redirect_to("/payment-method/edit");
    app.get("/payment-method?session_id=cs_test_card")
        .acting_as(&someone_else)
        .await
        .assert_not_found();
    app.get("/payment-method?session_id=not-a-checkout")
        .acting_as(&ben)
        .await
        .assert_not_found();

    assert_eq!(http.sent().len(), 2);

    let _paid_for_a_membership = stripe(
        json!({
            "id": "cs_test_example",
            "mode": "subscription",
            "status": "complete",
            "client_secret": null,
            "customer": "cus_ben",
            "subscription": null,
            "setup_intent": null,
        }),
        None,
        true,
    );

    app.get("/payment-method?session_id=cs_test_card")
        .acting_as(&ben)
        .await
        .assert_not_found();

    Ok(())
}
