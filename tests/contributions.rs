use std::collections::BTreeMap;

use app::jobs::RecordPaidCheckout;
use app::mail::PaymentReceipt;
use app::models::{Chapter, Contribution, Goal, Payment, Role, Share, Story, User, Writer};
use laravel::http::Method;
use laravel::http::client::{self, HttpFake};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;
use spatie_laravel_stripe_webhooks::webhook_client::WebhookCall;
use spatie_permission::HasRoles;

fn taking_payments() -> Application {
    app::testing::configure()
        .with_envs([("STRIPE_KEY", "pk_test_example"), ("STRIPE_SECRET", "sk_test_example")])
        .create()
}

/// The story The Lighthouse of Ada Quill, with one chapter that is out.
async fn story() -> laravel::Result<Story> {
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let story = create!(Story::factory() { writer: &writer, title: "The Lighthouse" }).await?;

    create!(Chapter::factory() {
        story: &story,
        published_at: Some(laravel::now().minus(1.day()).timestamp()),
    })
    .await?;

    Ok(story)
}

/// A goal of a story in euros, from 2.00 at a time.
async fn goal(story: &Story, position: i32, title: &str, target: u32) -> laravel::Result<Goal> {
    create!(Goal::factory() {
        story: story,
        position: position,
        title: title,
        target: target,
        minimum: 200_u32,
        currency: "eur",
    })
    .await
}

/// Money that someone gave before and that counts for a goal.
async fn given(goal: &Goal, amount: u32) -> laravel::Result<Contribution> {
    let contribution = create!(Contribution::factory() { story_id: goal.story_id, currency: "eur" }).await?;

    create!(Share {
        contribution_id: contribution.id,
        goal_id: goal.id,
        amount: amount,
    })
    .await?;

    Ok(contribution)
}

async fn collected(goal: &Goal) -> laravel::Result<u32> {
    Goal::find_or_fail(goal.id).await?.collected().await
}

async fn is_funded(goal: &Goal) -> laravel::Result<bool> {
    Ok(Goal::find_or_fail(goal.id).await?.funded_at.is_some())
}

/// The checkout `cs_test_goal` for a contribution to the goals of a story, as Stripe has it.
/// Nobody was logged in, and the giver filled in an email address at Stripe.
fn checkout(story: &Story, amount: u32, status: &str, payment_status: &str) -> Value {
    json!({
        "id": "cs_test_goal",
        "mode": "payment",
        "status": status,
        "payment_status": payment_status,
        "payment_intent": if status == "complete" { json!("pi_test_goal") } else { json!(null) },
        "amount_total": amount,
        "currency": "eur",
        "client_secret": "cs_secret_example",
        "customer": null,
        "customer_details": if status == "complete" { json!({ "email": "giver@example.com" }) } else { json!(null) },
        "subscription": null,
        "setup_intent": null,
        "metadata": {
            "purpose": "contribution",
            "story_id": story.id.to_string(),
            "name": "Ben",
        },
    })
}

/// Stripe, knowing the checkout `cs_test_goal` as given.
fn stripe(checkout: Value) -> HttpFake {
    client::fake()
        .with("api.stripe.com/v1/checkout/sessions/cs_test_goal*", checkout)
        .prevent_stray_requests()
}

/// Stripe, ready to start the checkout `cs_test_goal`.
fn stripe_starting_a_checkout() -> HttpFake {
    client::fake()
        .with(
            "api.stripe.com/v1/checkout/sessions",
            json!({
                "id": "cs_test_goal",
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
async fn the_page_of_a_story_shows_the_goal_that_collects(app: Application) -> laravel::Result<()> {
    let story = story().await?;
    let reached = create!(Goal::factory() {
        story: &story,
        position: 1,
        title: "A map of the island",
        funded_at: Some(laravel::now().timestamp()),
    })
    .await?;
    given(&reached, 5000).await?;
    let collecting = create!(Goal::factory() {
        story: &story,
        position: 2,
        title: "An extra chapter",
        description: Some("One more this month.".to_string()),
        target: 4000_u32,
        currency: "eur",
    })
    .await?;
    given(&collecting, 1000).await?;
    given(&collecting, 250).await?;
    goal(&story, 3, "A side story", 8000).await?;

    app.get("/stories/the-lighthouse")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("goal.title", "An extra chapter")
        .equals("goal.description", "One more this month.")
        .equals("goal.target", 4000)
        .equals("goal.collected", 1250)
        .equals("goal.currency", "eur");

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn anyone_can_open_the_form_to_contribute(app: Application) -> laravel::Result<()> {
    let story = story().await?;
    let goal = goal(&story, 1, "An extra chapter", 4000).await?;
    given(&goal, 1250).await?;
    let reader = create!(User::factory() { name: "Ben Reader" }).await?;

    app.get("/stories/the-lighthouse/contributions/create")
        .await
        .assert_ok()
        .assert_inertia()
        .component("stories/contributions/Create")
        .equals("story.title", "The Lighthouse")
        .equals("story.slug", "the-lighthouse")
        .equals("goal.title", "An extra chapter")
        .equals("goal.target", 4000)
        .equals("goal.collected", 1250)
        .equals("goal.minimum", 200)
        .equals("goal.currency", "eur")
        .equals("suggestions", json!([500, 1000, 2500]))
        .equals("name", json!(null));
    app.get("/stories/the-lighthouse/contributions/create")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("name", "Ben Reader");

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn the_amounts_to_pick_from_start_at_the_least_the_goal_takes(app: Application) -> laravel::Result<()> {
    let story = story().await?;
    create!(Goal::factory() { story: &story, target: 500_000_u32, minimum: 250_000_u32 }).await?;

    app.get("/stories/the-lighthouse/contributions/create")
        .await
        .assert_inertia()
        .equals("suggestions", json!([250_000, 500_000]));

    Ok(())
}

#[laravel::test]
async fn nobody_can_contribute_while_the_site_takes_no_payments(app: Application) -> laravel::Result<()> {
    let story = story().await?;
    goal(&story, 1, "An extra chapter", 4000).await?;

    app.get("/stories/the-lighthouse")
        .await
        .assert_inertia()
        .equals("goal", json!(null));
    app.get("/stories/the-lighthouse/contributions/create")
        .await
        .assert_not_found();
    app.post("/stories/the-lighthouse/contributions")
        .form([("amount", "5")])
        .await
        .assert_not_found();
    app.get("/stories/the-lighthouse/contributions/cs_test_goal")
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn there_is_nothing_to_give_to_without_a_goal_that_collects(app: Application) -> laravel::Result<()> {
    let story = story().await?;
    create!(Goal::factory() { story: &story, funded_at: Some(laravel::now().timestamp()) }).await?;
    let not_out = create!(Story::factory() { title: "The Harbour" }).await?;
    goal(&not_out, 1, "An extra chapter", 4000).await?;
    let http = client::fake().prevent_stray_requests();

    app.get("/stories/the-lighthouse")
        .await
        .assert_inertia()
        .equals("goal", json!(null));

    for story in ["the-lighthouse", "the-harbour"] {
        app.get(format!("/stories/{story}/contributions/create"))
            .await
            .assert_not_found();
        app.post(format!("/stories/{story}/contributions"))
            .form([("amount", "5")])
            .await
            .assert_not_found();
    }

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn someone_without_an_account_starts_a_contribution(app: Application) -> laravel::Result<()> {
    let story = story().await?;
    let story_id = story.id.to_string();
    goal(&story, 1, "An extra chapter", 4000).await?;
    let http = stripe_starting_a_checkout();

    app.post("/stories/the-lighthouse/contributions")
        .form([("amount", "7,50"), ("name", " Ben "), ("anonymous", "true")])
        .await
        .assert_redirect_to("/stories/the-lighthouse/contributions/cs_test_goal");

    http.assert_sent(|request| {
        let data = request.data();

        request.method() == Method::POST
            && request.url().ends_with("/v1/checkout/sessions")
            && data["mode"] == "payment"
            && data["ui_mode"] == "embedded_page"
            && data["adaptive_pricing[enabled]"] == "false"
            && data["line_items[0][quantity]"] == "1"
            // A contribution is paid in the currency of the goal.
            && data["line_items[0][price_data][currency]"] == "eur"
            && data["line_items[0][price_data][unit_amount]"] == "750"
            && data["line_items[0][price_data][product_data][name]"] == "Chapter goals of The Lighthouse"
            && data["metadata[purpose]"] == "contribution"
            && data["metadata[story_id]"] == story_id
            && data["metadata[name]"] == "Ben"
            && data.get("metadata[user_id]").is_none()
            && data.get("customer").is_none()
            && data.get("customer_email").is_none()
            && data["return_url"]
                .as_str()
                .is_some_and(|url| url.ends_with("/stories/the-lighthouse/contributions/{CHECKOUT_SESSION_ID}"))
    });

    // Nothing is kept until the money is paid.
    app.assert_database_empty("contributions").await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_reader_gives_under_the_name_of_their_account_or_without_a_name(app: Application) -> laravel::Result<()> {
    let story = story().await?;
    goal(&story, 1, "An extra chapter", 4000).await?;
    let reader = create!(User::factory() { name: "Ben Reader" }).await?;
    let reader_id = reader.id.to_string();
    let http = stripe_starting_a_checkout();

    app.post("/stories/the-lighthouse/contributions")
        .acting_as(&reader)
        .form([("amount", "25"), ("name", "Someone else")])
        .await
        .assert_redirect_to("/stories/the-lighthouse/contributions/cs_test_goal");

    http.assert_sent(|request| {
        let data = request.data();

        data["line_items[0][price_data][unit_amount]"] == "2500"
            && data["metadata[user_id]"] == reader_id
            && data["metadata[name]"] == "Ben Reader"
            && data["customer_email"] == reader.email
    });

    let http = stripe_starting_a_checkout();

    app.post("/stories/the-lighthouse/contributions")
        .acting_as(&reader)
        .form([("amount", "25"), ("anonymous", "true")])
        .await
        .assert_redirect();

    http.assert_sent(|request| {
        let data = request.data();

        data["metadata[user_id]"] == reader_id && data.get("metadata[name]").is_none()
    });

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn an_amount_that_does_not_fit_the_goal_is_refused(app: Application) -> laravel::Result<()> {
    let story = story().await?;
    goal(&story, 1, "An extra chapter", 4000).await?;
    let http = stripe_starting_a_checkout();

    for amount in ["", "1.99", "a lot", "10000", "5.123"] {
        app.post("/stories/the-lighthouse/contributions")
            .form([("amount", amount)])
            .await
            .assert_invalid(&["amount"]);
    }

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn the_least_of_the_goal_and_more_than_it_still_needs_are_taken(app: Application) -> laravel::Result<()> {
    let story = story().await?;
    goal(&story, 1, "An extra chapter", 4000).await?;
    let _http = stripe_starting_a_checkout();

    // What the goal has no room for goes on to the next goal.
    for amount in ["2", "9999.99"] {
        app.post("/stories/the-lighthouse/contributions")
            .form([("amount", amount)])
            .await
            .assert_redirect_to("/stories/the-lighthouse/contributions/cs_test_goal");
    }

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn the_giver_pays_in_a_form_of_stripe_inside_the_site(app: Application) -> laravel::Result<()> {
    let story = story().await?;
    let _http = stripe(checkout(&story, 750, "open", "unpaid"));

    app.get("/stories/the-lighthouse/contributions/cs_test_goal")
        .await
        .assert_ok()
        .assert_inertia()
        .component("stories/contributions/Show")
        .equals("story.title", "The Lighthouse")
        .equals("amount", 750)
        .equals("currency", "eur")
        .equals("stripe_key", "pk_test_example")
        .equals("client_secret", "cs_secret_example");

    app.assert_database_empty("contributions").await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_paid_contribution_is_kept_once_and_counts_for_the_goal(app: Application) -> laravel::Result<()> {
    let story = story().await?;
    let goal = goal(&story, 1, "An extra chapter", 4000).await?;
    given(&goal, 1000).await?;
    let _http = stripe(checkout(&story, 750, "complete", "paid"));
    let mail = mail::fake();

    for _ in 0..2 {
        app.get("/stories/the-lighthouse/contributions/cs_test_goal")
            .await
            .assert_redirect_to("/stories/the-lighthouse")
            .assert_session_has(
                "status",
                "Thank you! Your contribution of EUR 7.50 to the chapter goals of The Lighthouse came through.",
            );
    }

    let contribution = Contribution::query()
        .filter(Contribution::stripe_checkout_session_id.eq("cs_test_goal"))
        .first_or_fail()
        .await?;

    assert_eq!(contribution.story_id, story.id);
    assert_eq!(contribution.user_id, None);
    assert_eq!(contribution.name.as_deref(), Some("Ben"));
    assert_eq!(contribution.email, "giver@example.com");
    assert_eq!(contribution.currency, "eur");
    assert_eq!(contribution.waiting, 0);

    let payment = Payment::query().first_or_fail().await?;

    assert_eq!(payment.contribution_id, Some(contribution.id));
    assert_eq!(payment.writer_id, story.writer_id);
    assert_eq!(payment.user_id, None);
    assert_eq!(payment.amount, 750);
    assert_eq!(payment.currency, "eur");
    assert_eq!(payment.stripe_payment_intent_id.as_deref(), Some("pi_test_goal"));

    app.assert_database_count("payments", 1).await;
    app.assert_database_has(
        "contribution_shares",
        json!({ "contribution_id": contribution.id, "goal_id": goal.id, "amount": 750 }),
    )
    .await;
    assert_eq!(collected(&goal).await?, 1750);
    assert!(!is_funded(&goal).await?);
    mail.assert_queued_times::<PaymentReceipt>(1);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_contribution_of_a_reader_is_kept_with_their_account(app: Application) -> laravel::Result<()> {
    let story = story().await?;
    goal(&story, 1, "An extra chapter", 4000).await?;
    let reader = User::factory().create().await?;
    let mut checkout = checkout(&story, 750, "complete", "paid");
    checkout["metadata"]["user_id"] = json!(reader.id.to_string());
    checkout["metadata"].as_object_mut().unwrap().remove("name");
    checkout["customer_details"] = json!({ "email": "another@example.com" });
    let _http = stripe(checkout);
    let mail = mail::fake();

    app.get("/stories/the-lighthouse/contributions/cs_test_goal")
        .acting_as(&reader)
        .await
        .assert_redirect_to("/stories/the-lighthouse");

    let contribution = Contribution::query().first_or_fail().await?;

    assert_eq!(contribution.user_id, Some(reader.id));
    assert_eq!(contribution.name, None);
    assert_eq!(contribution.email, reader.email);
    app.assert_database_has("payments", json!({ "user_id": reader.id, "amount": 750 }))
        .await;
    mail.assert_queued_where::<PaymentReceipt>(|queued| {
        queued.has_to(&reader.email) && queued.html().is_some_and(|html| html.contains("/payments\""))
    });

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn what_a_goal_has_no_room_for_goes_on_to_the_next_goals(app: Application) -> laravel::Result<()> {
    let story = story().await?;
    let first = goal(&story, 1, "An extra chapter", 1000).await?;
    given(&first, 600).await?;
    let second = goal(&story, 2, "A side story", 300).await?;
    let third = goal(&story, 3, "A map of the island", 5000).await?;
    let _http = stripe(checkout(&story, 950, "complete", "paid"));

    app.get("/stories/the-lighthouse/contributions/cs_test_goal")
        .await
        .assert_redirect_to("/stories/the-lighthouse");

    assert_eq!(collected(&first).await?, 1000);
    assert_eq!(collected(&second).await?, 300);
    assert_eq!(collected(&third).await?, 250);
    assert!(is_funded(&first).await?);
    assert!(is_funded(&second).await?);
    assert!(!is_funded(&third).await?);
    app.assert_database_has(
        "contributions",
        json!({ "stripe_checkout_session_id": "cs_test_goal", "waiting": 0 }),
    )
    .await;

    // The third goal collects now.
    app.get("/stories/the-lighthouse")
        .await
        .assert_inertia()
        .equals("goal.title", "A map of the island")
        .equals("goal.collected", 250);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn money_above_the_last_goal_waits_for_the_next_goal_the_writer_adds(app: Application) -> laravel::Result<()> {
    let story = story().await?;
    let writer = story.writer().first_or_fail().await?.user().first_or_fail().await?;
    writer.assign_role(Role::Writer).await?;
    let only = goal(&story, 1, "An extra chapter", 500).await?;
    let _http = stripe(checkout(&story, 750, "complete", "paid"));

    app.get("/stories/the-lighthouse/contributions/cs_test_goal")
        .await
        .assert_redirect_to("/stories/the-lighthouse");

    assert!(is_funded(&only).await?);
    assert_eq!(collected(&only).await?, 500);
    app.assert_database_has(
        "contributions",
        json!({ "stripe_checkout_session_id": "cs_test_goal", "waiting": 250 }),
    )
    .await;

    let goals = format!("/writing/stories/{}/goals", story.id);

    app.get(&goals)
        .acting_as(&writer)
        .await
        .assert_inertia()
        .equals("waiting", json!([{ "amount": 250, "currency": "eur" }]));

    // A goal in another currency cannot take the money, and neither can a goal behind it.
    app.post(&goals)
        .acting_as(&writer)
        .form([("title", "A side story"), ("target", "10")])
        .await
        .assert_redirect_to(&goals);

    let in_dollars = Goal::query()
        .filter(Goal::title.eq("A side story"))
        .first_or_fail()
        .await?;

    assert_eq!(collected(&in_dollars).await?, 0);

    in_dollars.delete().await?;
    let next = goal(&story, 2, "A map of the island", 200).await?;
    let after = goal(&story, 3, "A side story", 1000).await?;
    story.fill_goals().await?;

    assert!(is_funded(&next).await?);
    assert_eq!(collected(&after).await?, 50);
    app.assert_database_has(
        "contributions",
        json!({ "stripe_checkout_session_id": "cs_test_goal", "waiting": 0 }),
    )
    .await;
    app.get(&goals)
        .acting_as(&writer)
        .await
        .assert_inertia()
        .has_count("waiting", 0);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_contribution_the_bank_has_not_paid_yet_does_not_count(app: Application) -> laravel::Result<()> {
    let story = story().await?;
    let goal = goal(&story, 1, "An extra chapter", 4000).await?;
    let _http = stripe(checkout(&story, 750, "complete", "unpaid"));

    app.get("/stories/the-lighthouse/contributions/cs_test_goal")
        .await
        .assert_redirect_to("/stories/the-lighthouse")
        .assert_session_has(
            "status",
            "Thank you! Your contribution of EUR 7.50 to the chapter goals of The Lighthouse is on its way. It counts when the bank has paid it, which can take a few days.",
        );

    app.assert_database_empty("contributions").await;
    assert_eq!(collected(&goal).await?, 0);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_checkout_that_ran_out_of_time_leads_back_to_the_form(app: Application) -> laravel::Result<()> {
    let story = story().await?;
    let _http = stripe(checkout(&story, 750, "expired", "unpaid"));

    app.get("/stories/the-lighthouse/contributions/cs_test_goal")
        .await
        .assert_redirect_to("/stories/the-lighthouse/contributions/create");

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn only_a_contribution_to_this_story_can_be_paid_on_the_page(app: Application) -> laravel::Result<()> {
    let story = story().await?;
    let another = create!(Story::factory() { title: "The Harbour" }).await?;
    let mut a_donation = checkout(&story, 750, "complete", "paid");
    a_donation["metadata"]["purpose"] = json!("donation");

    for other in [checkout(&another, 750, "complete", "paid"), a_donation] {
        let _http = stripe(other);

        app.get("/stories/the-lighthouse/contributions/cs_test_goal")
            .await
            .assert_not_found();
    }

    let _http = client::fake()
        .with("api.stripe.com/v1/checkout/sessions/*", client::response().status(404))
        .prevent_stray_requests();

    app.get("/stories/the-lighthouse/contributions/cs_test_unknown")
        .await
        .assert_not_found();
    app.get("/stories/the-lighthouse/contributions/not-a-checkout")
        .await
        .assert_not_found();

    app.assert_database_empty("contributions").await;

    Ok(())
}

#[laravel::test]
async fn a_contribution_that_stripe_reports_as_paid_is_kept_once(app: Application) -> laravel::Result<()> {
    let story = story().await?;
    let goal = goal(&story, 1, "An extra chapter", 4000).await?;
    let mail = mail::fake();

    report(
        &app,
        "checkout.session.completed",
        checkout(&story, 750, "complete", "unpaid"),
    )
    .await;

    app.assert_database_empty("contributions").await;

    report(
        &app,
        "checkout.session.async_payment_succeeded",
        checkout(&story, 750, "complete", "paid"),
    )
    .await;
    report(
        &app,
        "checkout.session.completed",
        checkout(&story, 750, "complete", "paid"),
    )
    .await;

    app.assert_database_count("contributions", 1).await;
    app.assert_database_count("payments", 1).await;
    app.assert_database_count("contribution_shares", 1).await;
    assert_eq!(collected(&goal).await?, 750);
    mail.assert_queued_times::<PaymentReceipt>(1);

    Ok(())
}

#[laravel::test]
async fn a_contribution_to_a_story_that_is_gone_is_left_alone(app: Application) -> laravel::Result<()> {
    let story = story().await?;
    let mut of_a_story_that_is_gone = checkout(&story, 750, "complete", "paid");
    of_a_story_that_is_gone["metadata"]["story_id"] = json!("999999");

    report(&app, "checkout.session.completed", of_a_story_that_is_gone).await;

    app.assert_database_empty("contributions").await;
    app.assert_database_empty("payments").await;

    Ok(())
}

#[laravel::test]
async fn the_giver_gets_a_receipt_by_email(app: Application) -> laravel::Result<()> {
    let story = story().await?;
    goal(&story, 1, "An extra chapter", 4000).await?;
    let mail = mail::fake();

    report(
        &app,
        "checkout.session.completed",
        checkout(&story, 750, "complete", "paid"),
    )
    .await;

    let payment = Payment::query().first_or_fail().await?;
    let receipt = format!("/receipts/{}?signature=", payment.id);

    mail.assert_queued_where::<PaymentReceipt>(|queued| {
        queued.has_to("giver@example.com")
            && queued.subject() == "Your receipt for EUR 7.50 to Ada Quill"
            && queued.html().is_some_and(|html| {
                html.contains("Your contribution to the chapter goals of The Lighthouse came through.")
                    && html.contains("Chapter goals of The Lighthouse")
                    && html.contains(&receipt)
                    && html.contains("/stories/the-lighthouse\"")
                    // The giver has no account, so there is no page with payments to point to.
                    && !html.contains("/payments")
            })
    });

    Ok(())
}

#[laravel::test]
async fn a_contribution_is_among_the_payments_of_the_reader_and_of_the_writer(app: Application) -> laravel::Result<()> {
    let story = story().await?;
    let writer = story.writer().first_or_fail().await?.user().first_or_fail().await?;
    writer.assign_role(Role::Writer).await?;
    goal(&story, 1, "An extra chapter", 4000).await?;
    let reader = create!(User::factory() { name: "Ben Reader" }).await?;
    let mut by_a_reader = checkout(&story, 750, "complete", "paid");
    by_a_reader["metadata"]["user_id"] = json!(reader.id.to_string());
    by_a_reader["metadata"].as_object_mut().unwrap().remove("name");
    let mut by_a_guest = checkout(&story, 500, "complete", "paid");
    by_a_guest["id"] = json!("cs_test_guest");
    by_a_guest["payment_intent"] = json!("pi_test_guest");

    report(&app, "checkout.session.completed", by_a_reader).await;
    report(&app, "checkout.session.completed", by_a_guest).await;

    app.get("/payments")
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("payments.data", 1)
        .equals("payments.data.0.amount", 750)
        .equals("payments.data.0.writer", "Ada Quill")
        .equals("payments.data.0.story", "The Lighthouse")
        .equals("payments.data.0.donation_id", json!(null))
        .equals("payments.data.0.purchase_id", json!(null))
        .has("payments.data.0.contribution_id");

    // The reader asked not to be named, so the writer does not see the name of their account either.
    app.get("/writing/payments")
        .acting_as(&writer)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("payments.data", 2)
        .equals("payments.data.0.amount", 500)
        .equals("payments.data.0.contributor", "Ben")
        .equals("payments.data.0.story", "The Lighthouse")
        .equals("payments.data.1.amount", 750)
        .equals("payments.data.1.contributor", json!(null))
        .equals("payments.data.1.reader", json!(null))
        .equals("payments.data.1.story", "The Lighthouse");

    Ok(())
}
