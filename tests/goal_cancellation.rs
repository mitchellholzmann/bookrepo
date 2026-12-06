use std::collections::BTreeMap;

use app::jobs::{RecordRefund, RefundShare};
use app::mail::PaymentRefunded;
use app::models::{Chapter, Contribution, Goal, Payment, Refund, Role, Share, Story, User, Writer};
use laravel::http::Method;
use laravel::http::client::{self, HttpFake, Request};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::{mail, queue};
use serde_json::Value;
use spatie_laravel_stripe_webhooks::webhook_client::WebhookCall;
use spatie_permission::HasRoles;

const CANCELLED: &str = "The goal is cancelled. The readers who gave get back what they gave, and an email about it.";

fn taking_payments() -> Application {
    app::testing::configure()
        .with_envs([("STRIPE_KEY", "pk_test_example"), ("STRIPE_SECRET", "sk_test_example")])
        .create()
}

/// Ada Quill and her story The Lighthouse, with one chapter that is out.
async fn story() -> laravel::Result<(User, Story)> {
    let user = User::factory().create().await?;
    user.assign_role(Role::Writer).await?;

    let writer = create!(Writer::factory() { user: &user, pen_name: "Ada Quill" }).await?;
    let story = create!(Story::factory() { writer: &writer, title: "The Lighthouse" }).await?;
    create!(Chapter::factory() {
        story: &story,
        published_at: Some(laravel::now().minus(1.day()).timestamp()),
    })
    .await?;

    Ok((user, story))
}

/// A goal of a story in euros.
async fn goal(story: &Story, position: i32, title: &str, target: u32) -> laravel::Result<Goal> {
    create!(Goal::factory() {
        story: story,
        position: position,
        title: title,
        target: target,
        currency: "eur",
    })
    .await
}

async fn reach(goal: &Goal) -> laravel::Result<()> {
    update!(Goal::query().filter(Goal::id.eq(goal.id)) { funded_at: Some(laravel::now().timestamp()) }).await?;

    Ok(())
}

/// A contribution to the story of the goals, which Stripe knows as this payment.
/// Each part of it counts for one goal.
async fn contribution(payment_intent: &str, parts: &[(&Goal, u32)]) -> laravel::Result<(Contribution, Payment)> {
    let story = Story::find_or_fail(parts[0].0.story_id).await?;
    let contribution = create!(Contribution::factory() { story_id: story.id, currency: "eur" }).await?;
    let payment = create!(Payment {
        writer_id: story.writer_id,
        contribution_id: Some(contribution.id),
        amount: parts.iter().map(|(_, amount)| amount).sum::<u32>(),
        currency: "eur",
        stripe_payment_intent_id: Some(payment_intent.to_string()),
        paid_at: laravel::now().minus(1.day()).timestamp(),
        ..
    })
    .await?;

    for (goal, amount) in parts {
        create!(Share {
            contribution_id: contribution.id,
            goal_id: goal.id,
            amount: *amount,
        })
        .await?;
    }

    Ok((contribution, payment))
}

async fn share_of(contribution: &Contribution, goal: &Goal) -> laravel::Result<Option<Share>> {
    Share::query()
        .filter(Share::contribution_id.eq(contribution.id))
        .filter(Share::goal_id.eq(goal.id))
        .first()
        .await
}

/// A refund as Stripe gives it.
fn refund(id: &str, payment_intent: &str, amount: u32, metadata: Value) -> Value {
    json!({
        "id": id,
        "object": "refund",
        "amount": amount,
        "charge": "ch_test",
        "created": laravel::now().timestamp().as_second(),
        "currency": "eur",
        "metadata": metadata,
        "payment_intent": payment_intent,
        "reason": null,
        "status": "succeeded",
    })
}

/// Stripe, giving back whatever it is asked to.
fn stripe_giving_back() -> HttpFake {
    let refunds = |request: &Request| {
        let data = request.data();
        let text = |field: &str| data[field].as_str().unwrap_or_default().to_string();

        client::response().json(refund(
            &format!("re_share_{}", text("metadata[share_id]")),
            &text("payment_intent"),
            text("amount").parse().unwrap_or_default(),
            json!({ "goal_id": text("metadata[goal_id]"), "share_id": text("metadata[share_id]") }),
        ))
    };

    client::fake()
        .with("api.stripe.com/v1/refunds*", refunds)
        .prevent_stray_requests()
}

/// Stripe, refusing every refund and knowing of none.
fn stripe_refusing() -> HttpFake {
    let refunds = |request: &Request| {
        if request.method() == Method::POST {
            client::response()
                .status(400)
                .json(json!({ "error": { "type": "invalid_request_error" } }))
        } else {
            client::response().json(json!({ "object": "list", "has_more": false, "data": [] }))
        }
    };

    client::fake()
        .with("api.stripe.com/v1/refunds*", refunds)
        .prevent_stray_requests()
}

fn asked_to_give_back(http: &HttpFake) -> usize {
    http.sent()
        .iter()
        .filter(|request| request.method() == Method::POST && request.url().ends_with("/v1/refunds"))
        .count()
}

fn cancellation(goal: &Goal) -> String {
    format!("/writing/stories/{}/goals/{}/cancellation", goal.story_id, goal.id)
}

async fn is_cancelled(goal: &Goal) -> laravel::Result<bool> {
    Ok(Goal::find_or_fail(goal.id).await?.cancelled_at.is_some())
}

#[laravel::test(app = taking_payments)]
async fn a_writer_is_asked_before_a_goal_is_cancelled(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let extra = goal(&story, 1, "An extra chapter", 5000).await?;
    contribution("pi_one", &[(&extra, 1000)]).await?;
    contribution("pi_two", &[(&extra, 750)]).await?;

    app.get(format!("{}/create", cancellation(&extra)))
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("writing/goals/cancellation/Create")
        .equals("goal.title", "An extra chapter")
        .equals("goal.currency", "eur")
        .equals("goal.reached", false)
        .equals("contributions", 2)
        .equals("amount", 1750);

    app.get(format!("/writing/stories/{}/goals/{}/edit", story.id, extra.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("goal.can_be_cancelled", true)
        .equals("goal.cancelled_at", json!(null));

    assert!(!is_cancelled(&extra).await?);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn cancelling_a_goal_gives_back_what_readers_gave_for_it(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let extra = goal(&story, 1, "An extra chapter", 5000).await?;
    let (first, first_payment) = contribution("pi_one", &[(&extra, 1000)]).await?;
    let (second, _) = contribution("pi_two", &[(&extra, 750)]).await?;
    let share = share_of(&first, &extra)
        .await?
        .expect("the share of the first contribution");
    let (goal_id, share_id) = (extra.id.to_string(), share.id.to_string());
    let http = stripe_giving_back();
    let mail = mail::fake();

    app.post(cancellation(&extra))
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/writing/stories/{}/goals", story.id))
        .assert_session_has("status", CANCELLED);

    assert!(is_cancelled(&extra).await?);
    assert_eq!(asked_to_give_back(&http), 2);
    http.assert_sent(|request| {
        let data = request.data();

        request.method() == Method::POST
            && data["payment_intent"] == "pi_one"
            && data["amount"] == "1000"
            && data["metadata[goal_id]"] == goal_id
            && data["metadata[share_id]"] == share_id
            // Asking twice for the same share gives the same refund.
            && request.has_header("idempotency-key", &format!("pi_one-share-{}", share.id))
    });

    app.assert_database_has(
        "refunds",
        json!({ "payment_id": first_payment.id, "amount": 1000, "goal_id": extra.id }),
    )
    .await;
    app.assert_database_count("refunds", 2).await;
    app.assert_database_empty("contribution_shares").await;
    assert!(share_of(&second, &extra).await?.is_none());

    mail.assert_queued_times::<PaymentRefunded>(2);
    mail.assert_queued_where::<PaymentRefunded>(|queued| {
        queued.has_to(&first.email)
            && queued.html().is_some_and(|html| {
                html.contains("The EUR 10.00 you paid to Ada Quill on")
                    && html.contains(
                        "Ada Quill cancelled the chapter goal An extra chapter, so what you gave for it comes back.",
                    )
            })
    });

    app.get(format!("/writing/stories/{}/goals", story.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has("goals.0.cancelled_at")
        .equals("goals.0.to_give_back", 0)
        .equals("goals.0.has_money", false);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn only_the_part_for_the_cancelled_goal_goes_back(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let slug = story.slug.clone().unwrap_or_default();
    let extra = goal(&story, 1, "An extra chapter", 1000).await?;
    reach(&extra).await?;
    let side = goal(&story, 2, "A side story", 5000).await?;
    let (given, payment) = contribution("pi_both", &[(&extra, 1000), (&side, 200)]).await?;
    let http = stripe_giving_back();
    let mail = mail::fake();

    app.get(format!("/stories/{slug}"))
        .await
        .assert_inertia()
        .has_count("awaited_goals", 1);

    app.post(cancellation(&extra))
        .acting_as(&user)
        .await
        .assert_session_has("status", CANCELLED);

    assert_eq!(asked_to_give_back(&http), 1);
    http.assert_sent(|request| request.method() == Method::POST && request.data()["amount"] == "1000");
    app.assert_database_has("refunds", json!({ "payment_id": payment.id, "amount": 1000 }))
        .await;

    // What counted for the next goal still does.
    assert!(share_of(&given, &extra).await?.is_none());
    assert_eq!(share_of(&given, &side).await?.map(|share| share.amount), Some(200));

    mail.assert_queued_where::<PaymentRefunded>(|queued| {
        queued.html().is_some_and(|html| {
            html.contains("EUR 10.00 of the EUR 12.00 you paid to Ada Quill on")
                && html.contains("cancelled the chapter goal An extra chapter")
                && !html.contains("With the money back")
        })
    });

    // Readers no longer see the goal as in progress, and the next one goes on collecting.
    app.get(format!("/stories/{slug}"))
        .await
        .assert_inertia()
        .has_count("awaited_goals", 0)
        .equals("goal.title", "A side story")
        .equals("goal.collected", 200);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn the_next_goal_collects_when_the_one_before_it_is_cancelled(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let slug = story.slug.clone().unwrap_or_default();
    let extra = goal(&story, 1, "An extra chapter", 5000).await?;
    goal(&story, 2, "A side story", 3000).await?;
    contribution("pi_one", &[(&extra, 1000)]).await?;
    let _http = stripe_giving_back();

    app.get(format!("/stories/{slug}"))
        .await
        .assert_inertia()
        .equals("goal.title", "An extra chapter");

    app.post(cancellation(&extra))
        .acting_as(&user)
        .await
        .assert_session_has("status", CANCELLED);

    app.get(format!("/stories/{slug}"))
        .await
        .assert_inertia()
        .equals("goal.title", "A side story")
        .equals("goal.collected", 0);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_goal_is_cancelled_only_while_readers_wait_for_what_they_gave_for(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let empty = goal(&story, 1, "A prequel", 5000).await?;
    let done = goal(&story, 2, "An extra chapter", 1000).await?;
    reach(&done).await?;
    contribution("pi_done", &[(&done, 1000)]).await?;
    let out = create!(Chapter::factory() {
        story: &story,
        position: 2,
        published_at: Some(laravel::now().minus(1.hour()).timestamp()),
    })
    .await?;
    update!(Goal::query().filter(Goal::id.eq(done.id)) { chapter_id: Some(out.id) }).await?;
    let http = stripe_giving_back();

    for goal in [&empty, &done] {
        app.get(format!("{}/create", cancellation(goal)))
            .acting_as(&user)
            .await
            .assert_redirect_to(format!("/writing/stories/{}/goals", story.id))
            .assert_session_has("status", "That goal cannot be cancelled.");

        app.post(cancellation(goal))
            .acting_as(&user)
            .await
            .assert_invalid(&["goal"]);

        assert!(!is_cancelled(goal).await?);
    }

    assert_eq!(asked_to_give_back(&http), 0);
    app.assert_database_count("contribution_shares", 1).await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_reached_goal_with_a_chapter_that_is_not_out_can_still_be_cancelled(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let extra = goal(&story, 1, "An extra chapter", 1000).await?;
    reach(&extra).await?;
    contribution("pi_one", &[(&extra, 1000)]).await?;
    let draft = create!(Chapter::factory() { story: &story, position: 2 }).await?;
    update!(Goal::query().filter(Goal::id.eq(extra.id)) { chapter_id: Some(draft.id) }).await?;
    let _http = stripe_giving_back();

    app.post(cancellation(&extra))
        .acting_as(&user)
        .await
        .assert_session_has("status", CANCELLED);

    // The chapter is the writer's to keep, but it no longer belongs to the goal.
    app.assert_database_has("goals", json!({ "id": extra.id, "chapter_id": null }))
        .await;
    assert!(is_cancelled(&extra).await?);

    app.put(format!("/writing/stories/{}/goals/{}/chapter", story.id, extra.id))
        .acting_as(&user)
        .json(json!({ "chapter": draft.id }))
        .await
        .assert_invalid(&["chapter"]);

    Ok(())
}

#[laravel::test]
async fn nothing_is_cancelled_while_the_site_takes_no_payments(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let extra = goal(&story, 1, "An extra chapter", 5000).await?;
    contribution("pi_one", &[(&extra, 1000)]).await?;

    app.post(cancellation(&extra))
        .acting_as(&user)
        .await
        .assert_invalid(&["goal"]);

    assert!(!is_cancelled(&extra).await?);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn cancelling_a_goal_is_for_the_writer_of_the_story(app: Application) -> laravel::Result<()> {
    let (_, story) = story().await?;
    let (another_writer, another_story) = self::story().await?;
    let extra = goal(&story, 1, "An extra chapter", 5000).await?;
    contribution("pi_one", &[(&extra, 1000)]).await?;
    let http = stripe_giving_back();

    app.get(format!("{}/create", cancellation(&extra)))
        .await
        .assert_redirect_to("/login");
    app.post(cancellation(&extra)).await.assert_redirect_to("/login");

    app.get(format!("{}/create", cancellation(&extra)))
        .acting_as(&another_writer)
        .await
        .assert_forbidden();
    app.post(cancellation(&extra))
        .acting_as(&another_writer)
        .await
        .assert_forbidden();

    app.post(format!(
        "/writing/stories/{}/goals/{}/cancellation",
        another_story.id, extra.id
    ))
    .acting_as(&another_writer)
    .await
    .assert_not_found();

    assert!(!is_cancelled(&extra).await?);
    assert_eq!(asked_to_give_back(&http), 0);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_share_that_stripe_does_not_give_back_stays_to_be_tried_again(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let extra = goal(&story, 1, "An extra chapter", 5000).await?;
    let (given, _) = contribution("pi_one", &[(&extra, 1000)]).await?;
    let share = share_of(&given, &extra).await?.expect("the share of the contribution");
    update!(Goal::query().filter(Goal::id.eq(extra.id)) { cancelled_at: Some(laravel::now().timestamp()) }).await?;

    {
        let _http = stripe_refusing();

        app.job(RefundShare { share_id: share.id }).await.assert_failed();
    }

    assert!(share_of(&given, &extra).await?.is_some());
    app.assert_database_empty("refunds").await;

    app.get(format!("/writing/stories/{}/goals/{}/edit", story.id, extra.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has("goal.cancelled_at")
        .equals("goal.can_be_cancelled", false)
        .equals("goal.to_give_back", 1)
        .equals("chapters", json!(null));

    // The writer asks for it once more.
    {
        let queue = queue::fake();

        app.post(cancellation(&extra))
            .acting_as(&user)
            .await
            .assert_session_has("status", CANCELLED);

        queue.assert_pushed_times::<RefundShare>(1);
        queue.assert_pushed_where::<RefundShare>(|job| job.share_id == share.id);
    }

    let _http = stripe_giving_back();

    app.job(RefundShare { share_id: share.id }).await.assert_succeeded();

    assert!(share_of(&given, &extra).await?.is_none());
    app.assert_database_count("refunds", 1).await;

    // A share that is gone asks Stripe for nothing.
    app.job(RefundShare { share_id: share.id }).await.assert_succeeded();
    app.assert_database_count("refunds", 1).await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn what_went_back_before_does_not_go_back_twice(app: Application) -> laravel::Result<()> {
    let (_, story) = story().await?;
    let extra = goal(&story, 1, "An extra chapter", 5000).await?;
    let (given, payment) = contribution("pi_one", &[(&extra, 1000)]).await?;
    let share = share_of(&given, &extra).await?.expect("the share of the contribution");
    create!(Refund::factory() { payment: &payment, amount: 600_u32, currency: "eur" }).await?;
    let http = stripe_giving_back();

    app.job(RefundShare { share_id: share.id }).await.assert_succeeded();

    http.assert_sent(|request| request.method() == Method::POST && request.data()["amount"] == "400");
    assert_eq!(asked_to_give_back(&http), 1);
    assert!(share_of(&given, &extra).await?.is_none());
    assert_eq!(payment.refunded().await?, 1000);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_refund_for_a_cancelled_goal_that_stripe_reports_takes_the_share_away(
    app: Application,
) -> laravel::Result<()> {
    let (_, story) = story().await?;
    let extra = goal(&story, 1, "An extra chapter", 1000).await?;
    let side = goal(&story, 2, "A side story", 5000).await?;
    let (given, _) = contribution("pi_both", &[(&extra, 1000), (&side, 200)]).await?;
    let share = share_of(&given, &extra).await?.expect("the share of the contribution");
    let _http = client::fake().prevent_stray_requests();
    let moment = laravel::now().timestamp().to_string();

    app.job(RecordRefund {
        webhook_call: WebhookCall {
            id: 1,
            name: "stripe".into(),
            url: "http://localhost/api/stripe/webhook".into(),
            headers: BTreeMap::new(),
            payload: json!({
                "id": "evt_test",
                "type": "refund.created",
                "data": { "object": refund(
                    "re_reported",
                    "pi_both",
                    1000,
                    json!({ "goal_id": extra.id.to_string(), "share_id": share.id.to_string() }),
                ) },
            }),
            attachments: None,
            exception: None,
            created_at: moment.clone(),
            updated_at: moment,
        },
    })
    .await
    .assert_succeeded();

    app.assert_database_has(
        "refunds",
        json!({ "stripe_refund_id": "re_reported", "goal_id": extra.id }),
    )
    .await;
    assert!(share_of(&given, &extra).await?.is_none());
    assert!(share_of(&given, &side).await?.is_some());

    // The job that asked for the refund finds nothing left to do.
    app.job(RefundShare { share_id: share.id }).await.assert_succeeded();

    Ok(())
}
