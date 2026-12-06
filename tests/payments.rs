use app::http::handlers::receipts;
use app::models::{Chapter, Donation, Membership, Payment, Purchase, Refund, Story, Tier, User, Writer};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::url;

fn taking_payments() -> Application {
    app::testing::configure()
        .with_envs([("STRIPE_KEY", "pk_test_example"), ("STRIPE_SECRET", "sk_test_example")])
        .create()
}

/// A reader with a membership of the writer with this pen name.
async fn member_of(reader: &User, pen_name: &str) -> laravel::Result<Membership> {
    let writer = create!(Writer::factory() { pen_name: pen_name }).await?;
    let tier = create!(Tier::factory() { writer: &writer }).await?;

    create!(Membership::factory() { user: reader, tier: &tier }).await
}

/// A payment for a membership, some days ago.
async fn paid(membership: &Membership, amount: u32, days_ago: i64) -> laravel::Result<Payment> {
    let tier = membership.tier().first_or_fail().await?;

    create!(Payment::factory() {
        user_id: membership.user_id,
        writer_id: tier.writer_id,
        membership: membership,
        amount: amount,
        currency: "eur",
        paid_at: laravel::now().minus(days_ago.days()).timestamp(),
    })
    .await
}

/// A donation to the writer with this pen name. Stripe knows its payment by an id that starts with `pi_once`.
/// Without a giver it comes from someone who was not logged in.
async fn gave(giver: Option<&User>, pen_name: &str) -> laravel::Result<Payment> {
    let writer = create!(Writer::factory() { pen_name: pen_name }).await?;
    let donation = create!(Donation::factory() { writer: &writer, user_id: giver.map(|giver| giver.id) }).await?;

    create!(Payment {
        user_id: donation.user_id,
        writer_id: writer.id,
        donation_id: Some(donation.id),
        amount: 750_u32,
        currency: "eur",
        stripe_payment_intent_id: Some(format!("pi_once_{}", donation.id)),
        paid_at: laravel::now().timestamp(),
        ..
    })
    .await
}

/// Stripe, knowing every payment that was made once, with the receipt of its charge.
fn stripe_with_the_receipt_of_a_payment() -> client::HttpFake {
    client::fake()
        .with(
            "api.stripe.com/v1/payment_intents/pi_once*",
            json!({
                "id": "pi_once",
                "latest_charge": {
                    "id": "ch_gift",
                    "receipt_url": "https://pay.stripe.com/receipts/payment/test_example",
                },
            }),
        )
        .prevent_stray_requests()
}

/// The path of the signed link to a receipt that an email carries.
fn signed_path(payment: &Payment) -> laravel::Result<String> {
    let link = url::signed_route(receipts::show, payment)?;
    let (_, path) = link.split_once("/receipts/").expect("the link points at the receipt");

    Ok(format!("/receipts/{path}"))
}

#[laravel::test]
async fn a_reader_sees_what_they_paid_with_the_newest_first(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let of_ada = member_of(&reader, "Ada Quill").await?;
    let of_cy = member_of(&reader, "Cy Marlow").await?;
    let someone_else = User::factory().create().await?;
    let of_someone_else = member_of(&someone_else, "Bo Reed").await?;

    let older = paid(&of_ada, 500, 31).await?;
    let newest = paid(&of_cy, 1250, 1).await?;
    paid(&of_someone_else, 900, 2).await?;

    app.get("/payments")
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .component("payments/Index")
        .has_count("payments.data", 2)
        .equals("payments.data.0.id", newest.id)
        .equals("payments.data.0.writer", "Cy Marlow")
        .equals("payments.data.0.amount", 1250)
        .equals("payments.data.0.currency", "eur")
        .has("payments.data.0.paid_at")
        .equals("payments.data.1.id", older.id)
        .equals("payments.data.1.writer", "Ada Quill");

    Ok(())
}

#[laravel::test]
async fn the_payments_are_for_readers_who_are_logged_in(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;

    app.get("/payments").await.assert_redirect_to("/login");
    app.get("/payments")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .has_count("payments.data", 0);

    Ok(())
}

#[laravel::test]
async fn the_payments_come_twenty_to_a_page(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let membership = member_of(&reader, "Ada Quill").await?;

    for month in 0..21 {
        paid(&membership, 500, month * 30).await?;
    }

    app.get("/payments")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .has_count("payments.data", 20)
        .has("payments.next_page_url");
    app.get("/payments?page=2")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .has_count("payments.data", 1);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_reader_goes_on_to_the_receipt_that_stripe_keeps(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let membership = member_of(&reader, "Ada Quill").await?;
    let payment = create!(Payment::factory() {
        user: &reader,
        membership: &membership,
        stripe_invoice_id: "in_ben",
    })
    .await?;
    let http = client::fake()
        .with(
            "api.stripe.com/v1/invoices/in_ben",
            json!({
                "id": "in_ben",
                "number": "TEST-0001",
                "currency": "eur",
                "amount_paid": 500,
                "hosted_invoice_url": "https://invoice.stripe.com/i/acct_test/test_example",
            }),
        )
        .prevent_stray_requests();

    app.get(format!("/payments/{}/receipt", payment.id))
        .acting_as(&reader)
        .await
        .assert_redirect_to("https://invoice.stripe.com/i/acct_test/test_example");

    assert_eq!(http.sent().len(), 1);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_receipt_is_only_for_the_reader_who_paid(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let someone_else = User::factory().create().await?;
    let membership = member_of(&reader, "Ada Quill").await?;
    let payment = create!(Payment::factory() {
        user: &reader,
        membership: &membership,
        stripe_invoice_id: "in_gone",
    })
    .await?;
    let receipt = format!("/payments/{}/receipt", payment.id);
    let http = client::fake()
        .with("api.stripe.com/v1/invoices/in_gone", client::response().status(404))
        .prevent_stray_requests();

    app.get(&receipt).await.assert_redirect_to("/login");
    app.get(&receipt).acting_as(&someone_else).await.assert_forbidden();
    http.assert_nothing_sent();

    // Stripe no longer knows the invoice.
    app.get(&receipt).acting_as(&reader).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_donation_stands_among_the_payments_of_the_reader_who_gave(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let membership = member_of(&reader, "Ada Quill").await?;
    let for_a_month = paid(&membership, 500, 3).await?;
    let donation = gave(Some(&reader), "Cy Marlow").await?;
    gave(None, "Bo Reed").await?;

    app.get("/payments")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .has_count("payments.data", 2)
        .equals("payments.data.0.id", donation.id)
        .equals("payments.data.0.donation_id", donation.donation_id)
        .equals("payments.data.0.writer", "Cy Marlow")
        .equals("payments.data.0.amount", 750)
        .equals("payments.data.1.id", for_a_month.id)
        .equals("payments.data.1.donation_id", json!(null));

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn the_receipt_of_a_donation_is_the_one_stripe_made_for_the_payment(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let donation = gave(Some(&reader), "Cy Marlow").await?;
    let http = stripe_with_the_receipt_of_a_payment();

    app.get(format!("/payments/{}/receipt", donation.id))
        .acting_as(&reader)
        .await
        .assert_redirect_to("https://pay.stripe.com/receipts/payment/test_example");

    http.assert_sent(|request| request.url().contains("/v1/payment_intents/pi_once_"));

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn the_link_in_an_email_opens_a_receipt_without_logging_in(app: Application) -> laravel::Result<()> {
    let donation = gave(None, "Cy Marlow").await?;
    let reader = User::factory().create().await?;
    let membership = member_of(&reader, "Ada Quill").await?;
    let for_a_month = create!(Payment::factory() {
        user: &reader,
        membership: &membership,
        stripe_invoice_id: "in_ben",
    })
    .await?;
    let _http = stripe_with_the_receipt_of_a_payment().with(
        "api.stripe.com/v1/invoices/in_ben",
        json!({
            "id": "in_ben",
            "currency": "eur",
            "amount_paid": 500,
            "hosted_invoice_url": "https://invoice.stripe.com/i/acct_test/test_example",
        }),
    );

    app.get(signed_path(&donation)?)
        .await
        .assert_redirect_to("https://pay.stripe.com/receipts/payment/test_example");
    app.get(signed_path(&for_a_month)?)
        .await
        .assert_redirect_to("https://invoice.stripe.com/i/acct_test/test_example");

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_receipt_link_without_a_valid_signature_is_refused(app: Application) -> laravel::Result<()> {
    let donation = gave(None, "Cy Marlow").await?;
    let other = gave(None, "Bo Reed").await?;
    let http = client::fake().prevent_stray_requests();
    let signature_of_other = signed_path(&other)?
        .split_once('?')
        .map(|(_, signature)| signature.to_string())
        .expect("the link is signed");

    app.get(format!("/receipts/{}", donation.id)).await.assert_forbidden();
    app.get(format!("/receipts/{}?{signature_of_other}", donation.id))
        .await
        .assert_forbidden();
    // The payments of someone without an account are nobody's to open after logging in.
    app.get(format!("/payments/{}/receipt", donation.id))
        .acting_as(&User::factory().create().await?)
        .await
        .assert_forbidden();

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn what_a_reader_bought_stands_among_their_payments_with_its_receipt(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let story = create!(Story::factory() { writer: &writer, title: "The Lighthouse" }).await?;
    let chapter = create!(Chapter::factory() { story: &story, title: "The Lamp" }).await?;
    let mut payments = Vec::new();

    for (chapter_id, amount, days_ago) in [(Some(chapter.id), 150_u32, 2), (None, 2500, 1)] {
        let purchase = create!(Purchase::factory() { user: &reader, story: &story, chapter_id: chapter_id }).await?;

        payments.push(
            create!(Payment {
                user_id: Some(reader.id),
                writer_id: writer.id,
                purchase_id: Some(purchase.id),
                amount: amount,
                currency: "eur",
                stripe_payment_intent_id: Some(format!("pi_once_{}", purchase.id)),
                paid_at: laravel::now().minus(i64::from(days_ago).days()).timestamp(),
                ..
            })
            .await?,
        );
    }

    app.get("/payments")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .has_count("payments.data", 2)
        .equals("payments.data.0.id", payments[1].id)
        .equals("payments.data.0.purchase_id", payments[1].purchase_id)
        .equals("payments.data.0.story", "The Lighthouse")
        .equals("payments.data.0.chapter", json!(null))
        .equals("payments.data.0.amount", 2500)
        .equals("payments.data.1.story", "The Lighthouse")
        .equals("payments.data.1.chapter", "The Lamp")
        .equals("payments.data.1.donation_id", json!(null));

    // Stripe made no invoice, so the receipt is the one of the payment itself.
    let _http = stripe_with_the_receipt_of_a_payment();

    app.get(format!("/payments/{}/receipt", payments[0].id))
        .acting_as(&reader)
        .await
        .assert_redirect_to("https://pay.stripe.com/receipts/payment/test_example");

    Ok(())
}

#[laravel::test]
async fn a_reader_sees_what_went_back_of_a_payment(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let membership = member_of(&reader, "Ada Quill").await?;
    let kept = paid(&membership, 500, 60).await?;
    let in_parts = paid(&membership, 500, 30).await?;
    let in_full = paid(&membership, 500, 1).await?;
    // The database keeps a moment less precisely than the clock gives it, so these are whole seconds.
    let today = laravel::now().timestamp().as_second();
    let first = Timestamp::from_second(today - 20 * 86_400)?;
    let second = Timestamp::from_second(today - 10 * 86_400)?;

    create!(Refund::factory() { payment: &in_parts, amount: 100_u32, refunded_at: first }).await?;
    create!(Refund::factory() { payment: &in_parts, amount: 150_u32, refunded_at: second }).await?;
    create!(Refund::factory() { payment: &in_full, amount: 500_u32 }).await?;

    app.get("/payments")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .has_count("payments.data", 3)
        .equals("payments.data.0.id", in_full.id)
        .equals("payments.data.0.refunded", 500)
        .has("payments.data.0.refunded_at")
        .equals("payments.data.1.id", in_parts.id)
        .equals("payments.data.1.refunded", 250)
        .equals("payments.data.1.refunded_at", second.to_string())
        .equals("payments.data.2.id", kept.id)
        .equals("payments.data.2.refunded", json!(null))
        .equals("payments.data.2.refunded_at", json!(null));

    Ok(())
}
