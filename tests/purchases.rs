use std::collections::BTreeMap;

use app::jobs::RecordPaidCheckout;
use app::mail::PaymentReceipt;
use app::models::{Chapter, Payment, Purchase, ReleaseMode, Story, Tier, User, Writer};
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

/// The Lighthouse of Ada Quill, with three chapters that came out a day after each other.
/// The two newest are closed to readers without a tier. A chapter costs 1.50 and the story 25.00.
async fn story() -> laravel::Result<(Story, Vec<Chapter>)> {
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let story = create!(Story::factory() {
        writer: &writer,
        title: "The Lighthouse",
        release_mode: ReleaseMode::ByChapters,
        public_wait: 2u32,
        chapter_price: Some(150u32),
        story_price: Some(2500u32),
    })
    .await?;
    let mut chapters = Vec::new();

    for position in 1..=3 {
        chapters.push(
            create!(Chapter::factory() {
                story: &story,
                position: position,
                title: format!("Chapter {position}"),
                published_at: Some(laravel::now().minus((3 - i64::from(position)).days()).timestamp()),
            })
            .await?,
        );
    }

    Ok((story, chapters))
}

fn page_of(chapter: &Chapter) -> String {
    format!("/stories/the-lighthouse/chapters/{}", chapter.id)
}

/// The checkout `cs_test_buy` of a reader, for a chapter of a story or for the whole story, as Stripe has it.
fn checkout(reader: &User, story: &Story, chapter: Option<&Chapter>, status: &str, payment_status: &str) -> Value {
    let mut checkout = json!({
        "id": "cs_test_buy",
        "mode": "payment",
        "status": status,
        "payment_status": payment_status,
        "payment_intent": if status == "complete" { json!("pi_test_buy") } else { json!(null) },
        "amount_total": if chapter.is_some() { 150 } else { 2500 },
        "currency": "eur",
        "client_secret": "cs_secret_example",
        "customer": null,
        "customer_details": { "email": reader.email },
        "subscription": null,
        "setup_intent": null,
        "metadata": {
            "purpose": "purchase",
            "user_id": reader.id.to_string(),
            "story_id": story.id.to_string(),
        },
    });

    if let Some(chapter) = chapter {
        checkout["metadata"]["chapter_id"] = json!(chapter.id.to_string());
    }

    checkout
}

/// Stripe, knowing the checkout `cs_test_buy` as given.
fn stripe(checkout: Value) -> HttpFake {
    client::fake()
        .with("api.stripe.com/v1/checkout/sessions/cs_test_buy*", checkout)
        .prevent_stray_requests()
}

/// Stripe, ready to start the checkout `cs_test_buy`.
fn stripe_starting_a_checkout() -> HttpFake {
    client::fake()
        .with(
            "api.stripe.com/v1/checkout/sessions",
            json!({
                "id": "cs_test_buy",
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

/// Stripe reports that a checkout is finished.
async fn report(app: &Application, checkout: Value) {
    let moment = laravel::now().timestamp().to_string();

    app.job(RecordPaidCheckout {
        webhook_call: WebhookCall {
            id: 1,
            name: "stripe".into(),
            url: "http://localhost/api/stripe/webhook".into(),
            headers: BTreeMap::new(),
            payload: json!({ "id": "evt_test", "type": "checkout.session.completed", "data": { "object": checkout } }),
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
async fn a_closed_chapter_shows_what_reading_on_costs(app: Application) -> laravel::Result<()> {
    let (_, chapters) = story().await?;

    app.get(page_of(&chapters[2]))
        .await
        .assert_inertia()
        .component("stories/chapters/Locked")
        .equals("chapter.id", chapters[2].id)
        .equals("offers.chapter", 150)
        .equals("offers.story", 2500)
        .equals("offers.currency", "eur");
    app.get("/stories/the-lighthouse")
        .await
        .assert_inertia()
        .equals("bought", false)
        .equals("offer.price", 2500)
        .equals("offer.currency", "eur");

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn what_has_no_price_or_is_kept_for_a_tier_is_not_offered(app: Application) -> laravel::Result<()> {
    let (mut story, chapters) = story().await?;
    let patron = create!(Tier::factory() { writer_id: story.writer_id, name: "Patron", level: 1 }).await?;
    let extra = create!(Chapter::factory() {
        story: &story,
        position: 4,
        published_at: Some(laravel::now().timestamp()),
        minimum_tier: &patron,
    })
    .await?;
    let reader = User::factory().create().await?;

    app.get(page_of(&extra))
        .await
        .assert_inertia()
        .component("stories/chapters/Locked")
        .equals("offers.chapter", json!(null))
        .equals("offers.story", json!(null));
    app.get(format!("{}/purchase/create", page_of(&extra)))
        .acting_as(&reader)
        .await
        .assert_not_found();

    laravel::model::update!(story {
        chapter_price: None::<u32>,
        story_price: None::<u32>
    })
    .await?;

    app.get(page_of(&chapters[2]))
        .await
        .assert_inertia()
        .equals("offers.chapter", json!(null))
        .equals("offers.story", json!(null));
    app.get("/stories/the-lighthouse")
        .await
        .assert_inertia()
        .equals("offer", json!(null));
    app.get(format!("{}/purchase/create", page_of(&chapters[2])))
        .acting_as(&reader)
        .await
        .assert_not_found();
    app.get("/stories/the-lighthouse/purchase/create")
        .acting_as(&reader)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn nothing_is_sold_while_the_site_takes_no_payments(app: Application) -> laravel::Result<()> {
    let (_, chapters) = story().await?;
    let reader = User::factory().create().await?;

    app.get(page_of(&chapters[2]))
        .await
        .assert_inertia()
        .equals("offers.chapter", json!(null))
        .equals("offers.story", json!(null));
    app.get("/stories/the-lighthouse")
        .await
        .assert_inertia()
        .equals("offer", json!(null));
    app.get(format!("{}/purchase/create", page_of(&chapters[2])))
        .acting_as(&reader)
        .await
        .assert_not_found();
    app.get("/stories/the-lighthouse/purchase/create")
        .acting_as(&reader)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn buying_needs_an_account(app: Application) -> laravel::Result<()> {
    let (_, chapters) = story().await?;
    let http = client::fake().prevent_stray_requests();

    app.get(format!("{}/purchase/create", page_of(&chapters[2])))
        .await
        .assert_redirect_to("/login");
    app.get("/stories/the-lighthouse/purchase/create")
        .await
        .assert_redirect_to("/login");

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_reader_pays_for_a_closed_chapter_in_a_form_of_stripe_inside_the_site(
    app: Application,
) -> laravel::Result<()> {
    let (story, chapters) = story().await?;
    let reader = User::factory().create().await?;
    let (reader_id, story_id, chapter_id) = (reader.id.to_string(), story.id.to_string(), chapters[2].id.to_string());
    let http = stripe_starting_a_checkout();

    app.get(format!("{}/purchase/create", page_of(&chapters[2])))
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .component("stories/chapters/purchase/Create")
        .equals("story.title", "The Lighthouse")
        .equals("chapter.id", chapters[2].id)
        .equals("chapter.number", 3)
        .equals("chapter.title", "Chapter 3")
        .equals("price", 150)
        .equals("currency", "eur")
        .equals("stripe_key", "pk_test_example")
        .equals("client_secret", "cs_secret_example");

    http.assert_sent(|request| {
        let data = request.data();

        request.method() == Method::POST
            && request.url().ends_with("/v1/checkout/sessions")
            && data["mode"] == "payment"
            && data["ui_mode"] == "embedded_page"
            && data["adaptive_pricing[enabled]"] == "false"
            && data["line_items[0][price_data][currency]"] == "eur"
            && data["line_items[0][price_data][unit_amount]"] == "150"
            && data["line_items[0][price_data][product_data][name]"] == "The Lighthouse: Chapter 3"
            && data["metadata[purpose]"] == "purchase"
            && data["metadata[user_id]"] == reader_id
            && data["metadata[story_id]"] == story_id
            && data["metadata[chapter_id]"] == chapter_id
            && data["customer_email"] == reader.email
            && data.get("submit_type").is_none()
            && data["return_url"].as_str().is_some_and(|url| {
                url.ends_with(&format!(
                    "/stories/the-lighthouse/chapters/{chapter_id}/purchase?session_id={{CHECKOUT_SESSION_ID}}"
                ))
            })
    });

    // Nothing is kept until the money is paid.
    app.assert_database_empty("purchases").await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_reader_pays_for_a_whole_story(app: Application) -> laravel::Result<()> {
    let (story, _) = story().await?;
    let reader = create!(User::factory() { stripe_customer_id: Some("cus_ben".to_string()) }).await?;
    let story_id = story.id.to_string();
    let http = stripe_starting_a_checkout();

    app.get("/stories/the-lighthouse/purchase/create")
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .component("stories/purchase/Create")
        .equals("story.title", "The Lighthouse")
        .equals("story.slug", "the-lighthouse")
        .equals("price", 2500)
        .equals("currency", "eur")
        .equals("client_secret", "cs_secret_example");

    http.assert_sent(|request| {
        let data = request.data();

        data["line_items[0][price_data][unit_amount]"] == "2500"
            && data["line_items[0][price_data][product_data][name]"] == "The Lighthouse, every chapter"
            && data["metadata[purpose]"] == "purchase"
            && data["metadata[story_id]"] == story_id
            && data.get("metadata[chapter_id]").is_none()
            && data["customer"] == "cus_ben"
            && data.get("customer_email").is_none()
            && data["return_url"]
                .as_str()
                .is_some_and(|url| url.ends_with("/stories/the-lighthouse/purchase?session_id={CHECKOUT_SESSION_ID}"))
    });

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_reader_is_not_asked_to_pay_for_what_they_can_read(app: Application) -> laravel::Result<()> {
    let (story, chapters) = story().await?;
    let reader = User::factory().create().await?;
    let who_bought_the_story = User::factory().create().await?;
    create!(Purchase::factory() { user: &reader, story: &story, chapter_id: Some(chapters[2].id) }).await?;
    create!(Purchase::factory() { user: &who_bought_the_story, story: &story }).await?;
    let http = client::fake().prevent_stray_requests();

    // The first chapter is open to everyone, and the reader bought the third.
    for chapter in [&chapters[0], &chapters[2]] {
        app.get(format!("{}/purchase/create", page_of(chapter)))
            .acting_as(&reader)
            .await
            .assert_redirect_to(page_of(chapter))
            .assert_session_has("status", "You can already read this chapter.");
    }

    app.get("/stories/the-lighthouse/purchase/create")
        .acting_as(&who_bought_the_story)
        .await
        .assert_redirect_to("/stories/the-lighthouse")
        .assert_session_has("status", "You already bought The Lighthouse.");
    app.get("/stories/the-lighthouse")
        .acting_as(&who_bought_the_story)
        .await
        .assert_inertia()
        .equals("bought", true)
        .equals("offer", json!(null));

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_paid_chapter_is_kept_once_and_opens_when_the_reader_comes_back(app: Application) -> laravel::Result<()> {
    let (story, chapters) = story().await?;
    let reader = User::factory().create().await?;
    let _http = stripe(checkout(&reader, &story, Some(&chapters[2]), "complete", "paid"));

    for _ in 0..2 {
        app.get(format!("{}/purchase?session_id=cs_test_buy", page_of(&chapters[2])))
            .acting_as(&reader)
            .await
            .assert_redirect_to(page_of(&chapters[2]))
            .assert_session_has("status", "Thank you! This chapter is yours to read for good.");
    }

    let purchase = Purchase::query().first_or_fail().await?;

    assert_eq!(purchase.user_id, reader.id);
    assert_eq!(purchase.story_id, story.id);
    assert_eq!(purchase.chapter_id, Some(chapters[2].id));
    assert_eq!(purchase.stripe_checkout_session_id, "cs_test_buy");

    let payment = Payment::query().first_or_fail().await?;

    assert_eq!(payment.purchase_id, Some(purchase.id));
    assert_eq!(payment.user_id, Some(reader.id));
    assert_eq!(payment.writer_id, story.writer_id);
    assert_eq!(payment.amount, 150);
    assert_eq!(payment.currency, "eur");
    assert_eq!(payment.stripe_payment_intent_id.as_deref(), Some("pi_test_buy"));
    assert_eq!(payment.membership_id, None);
    assert_eq!(payment.donation_id, None);

    app.assert_database_count("purchases", 1).await;
    app.assert_database_count("payments", 1).await;

    app.get(page_of(&chapters[2]))
        .acting_as(&reader)
        .await
        .assert_inertia()
        .component("stories/chapters/Show");
    app.get(page_of(&chapters[1]))
        .acting_as(&reader)
        .await
        .assert_inertia()
        .component("stories/chapters/Locked");

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_paid_story_opens_every_chapter_when_the_reader_comes_back(app: Application) -> laravel::Result<()> {
    let (story, chapters) = story().await?;
    let reader = User::factory().create().await?;
    let _http = stripe(checkout(&reader, &story, None, "complete", "paid"));

    app.get("/stories/the-lighthouse/purchase?session_id=cs_test_buy")
        .acting_as(&reader)
        .await
        .assert_redirect_to("/stories/the-lighthouse")
        .assert_session_has(
            "status",
            "Thank you! The Lighthouse is yours. Every chapter opens to you as soon as it is out.",
        );

    app.assert_database_has(
        "purchases",
        json!({ "user_id": reader.id, "story_id": story.id, "chapter_id": null }),
    )
    .await;
    app.assert_database_has("payments", json!({ "user_id": reader.id, "amount": 2500 }))
        .await;

    for chapter in &chapters {
        app.get(page_of(chapter))
            .acting_as(&reader)
            .await
            .assert_inertia()
            .component("stories/chapters/Show");
    }

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_purchase_the_bank_has_not_paid_yet_opens_nothing(app: Application) -> laravel::Result<()> {
    let (story, chapters) = story().await?;
    let reader = User::factory().create().await?;
    let _http = stripe(checkout(&reader, &story, Some(&chapters[2]), "complete", "unpaid"));

    app.get(format!("{}/purchase?session_id=cs_test_buy", page_of(&chapters[2])))
        .acting_as(&reader)
        .await
        .assert_redirect_to(page_of(&chapters[2]))
        .assert_session_has(
            "status",
            "Thank you! Your payment is on its way. The chapter opens to you when the bank has paid it, which can take a few days.",
        );

    app.assert_database_empty("purchases").await;
    app.assert_database_empty("payments").await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_checkout_that_is_not_finished_leads_back_to_the_page_to_pay(app: Application) -> laravel::Result<()> {
    let (story, chapters) = story().await?;
    let reader = User::factory().create().await?;

    {
        let _http = stripe(checkout(&reader, &story, Some(&chapters[2]), "open", "unpaid"));

        app.get(format!("{}/purchase?session_id=cs_test_buy", page_of(&chapters[2])))
            .acting_as(&reader)
            .await
            .assert_redirect_to(format!("{}/purchase/create", page_of(&chapters[2])));
    }

    let _http = stripe(checkout(&reader, &story, None, "expired", "unpaid"));

    app.get("/stories/the-lighthouse/purchase?session_id=cs_test_buy")
        .acting_as(&reader)
        .await
        .assert_redirect_to("/stories/the-lighthouse/purchase/create");

    app.assert_database_empty("purchases").await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn only_the_readers_own_checkout_for_this_chapter_or_story_counts(app: Application) -> laravel::Result<()> {
    let (story, chapters) = story().await?;
    let reader = User::factory().create().await?;
    let someone_else = User::factory().create().await?;
    let back_from_chapter = format!("{}/purchase?session_id=cs_test_buy", page_of(&chapters[2]));
    let back_from_story = "/stories/the-lighthouse/purchase?session_id=cs_test_buy";

    {
        let _http = stripe(checkout(&reader, &story, Some(&chapters[2]), "complete", "paid"));

        app.get(&back_from_chapter)
            .acting_as(&someone_else)
            .await
            .assert_not_found();
        app.get(format!("{}/purchase?session_id=cs_test_buy", page_of(&chapters[1])))
            .acting_as(&reader)
            .await
            .assert_not_found();
        // A checkout for one chapter does not buy the whole story.
        app.get(back_from_story).acting_as(&reader).await.assert_not_found();
    }

    {
        let _http = stripe(checkout(&reader, &story, None, "complete", "paid"));

        app.get(&back_from_chapter).acting_as(&reader).await.assert_not_found();
    }

    let mut donation = checkout(&reader, &story, None, "complete", "paid");
    donation["metadata"]["purpose"] = json!("donation");
    let _http = stripe(donation);

    app.get(back_from_story).acting_as(&reader).await.assert_not_found();
    app.get("/stories/the-lighthouse/purchase?session_id=not-a-checkout")
        .acting_as(&reader)
        .await
        .assert_not_found();

    app.assert_database_empty("purchases").await;

    Ok(())
}

#[laravel::test]
async fn a_purchase_that_stripe_reports_as_paid_is_kept_once(app: Application) -> laravel::Result<()> {
    let (story, chapters) = story().await?;
    let reader = User::factory().create().await?;

    report(
        &app,
        checkout(&reader, &story, Some(&chapters[2]), "complete", "unpaid"),
    )
    .await;

    app.assert_database_empty("purchases").await;

    for _ in 0..2 {
        report(&app, checkout(&reader, &story, Some(&chapters[2]), "complete", "paid")).await;
    }

    app.assert_database_count("purchases", 1).await;
    app.assert_database_count("payments", 1).await;
    app.assert_database_has(
        "purchases",
        json!({ "user_id": reader.id, "story_id": story.id, "chapter_id": chapters[2].id }),
    )
    .await;
    app.assert_database_empty("donations").await;

    Ok(())
}

#[laravel::test]
async fn a_reported_purchase_of_something_that_is_gone_is_left_alone(app: Application) -> laravel::Result<()> {
    let (story, _) = story().await?;
    let reader = User::factory().create().await?;
    let chapter_of_another_story = Chapter::factory().create().await?;
    let mut of_a_story_that_is_gone = checkout(&reader, &story, None, "complete", "paid");
    of_a_story_that_is_gone["metadata"]["story_id"] = json!("999999");
    let mut of_a_reader_who_is_gone = checkout(&reader, &story, None, "complete", "paid");
    of_a_reader_who_is_gone["metadata"]["user_id"] = json!("999999");

    for other in [
        checkout(&reader, &story, Some(&chapter_of_another_story), "complete", "paid"),
        of_a_story_that_is_gone,
        of_a_reader_who_is_gone,
    ] {
        report(&app, other).await;
    }

    app.assert_database_empty("purchases").await;
    app.assert_database_empty("payments").await;

    Ok(())
}

#[laravel::test]
async fn the_buyer_of_a_chapter_gets_a_receipt_by_email(app: Application) -> laravel::Result<()> {
    let (story, chapters) = story().await?;
    let reader = User::factory().create().await?;
    let mail = mail::fake();

    for _ in 0..2 {
        report(&app, checkout(&reader, &story, Some(&chapters[2]), "complete", "paid")).await;
    }

    let payment = Payment::query().first_or_fail().await?;
    let receipt = format!("/receipts/{}?signature=", payment.id);

    mail.assert_queued_times::<PaymentReceipt>(1);
    mail.assert_queued_where::<PaymentReceipt>(|queued| {
        queued.has_to(&reader.email)
            && queued.subject() == "Your receipt for EUR 1.50 to Ada Quill"
            && queued.html().is_some_and(|html| {
                html.contains("Your payment for the chapter Chapter 3 of The Lighthouse came through.")
                    && html.contains("The Lighthouse, chapter Chapter 3")
                    && html.contains(&receipt)
                    && html.contains(&page_of(&chapters[2]))
                    && html.contains("/payments\"")
            })
    });

    Ok(())
}

#[laravel::test]
async fn the_buyer_of_a_story_gets_a_receipt_by_email(app: Application) -> laravel::Result<()> {
    let (story, _) = story().await?;
    let reader = User::factory().create().await?;
    let mail = mail::fake();

    report(&app, checkout(&reader, &story, None, "complete", "paid")).await;

    mail.assert_queued_where::<PaymentReceipt>(|queued| {
        queued.has_to(&reader.email)
            && queued.subject() == "Your receipt for EUR 25.00 to Ada Quill"
            && queued.html().is_some_and(|html| {
                html.contains("Your payment for The Lighthouse came through.")
                    && html.contains("The Lighthouse, the whole story")
                    && html.contains("/stories/the-lighthouse\"")
            })
    });

    Ok(())
}
