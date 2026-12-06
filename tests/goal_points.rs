use app::jobs::RefundShare;
use app::mail::{PaymentRefunded, PointsCameBack};
use app::models::{Chapter, Contribution, Goal, Payment, PointChange, PointEntry, Role, Share, Story, User, Writer};
use laravel::http::client::{self, HttpFake, Request};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use spatie_permission::HasRoles;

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

/// Ben Reader, with points to use with the writer of a story. They run out in this many days.
async fn reader_with(points: u32, story: &Story, days_left: i64) -> laravel::Result<User> {
    let reader = create!(User::factory() { name: "Ben Reader" }).await?;
    more_points(&reader, points, story, days_left).await?;

    Ok(reader)
}

async fn more_points(reader: &User, points: u32, story: &Story, days_left: i64) -> laravel::Result<PointEntry> {
    create!(PointEntry::factory() {
        user: reader,
        writer_id: story.writer_id,
        amount: points.cast_signed(),
        remaining: points,
        expires_at: Some(laravel::now().plus(days_left.days()).timestamp()),
    })
    .await
}

/// Money that someone paid for a goal before. Stripe knows the payment by this id.
async fn paid(goal: &Goal, amount: u32, payment_intent: &str) -> laravel::Result<Contribution> {
    let story = Story::find_or_fail(goal.story_id).await?;
    let contribution = create!(Contribution::factory() { story: &story, currency: "eur" }).await?;

    create!(Payment {
        writer_id: story.writer_id,
        contribution_id: Some(contribution.id),
        amount: amount,
        currency: "eur",
        stripe_payment_intent_id: Some(payment_intent.to_string()),
        paid_at: laravel::now().minus(1.day()).timestamp(),
        ..
    })
    .await?;
    create!(Share {
        contribution_id: contribution.id,
        goal_id: goal.id,
        amount: amount,
    })
    .await?;

    Ok(contribution)
}

fn points_of(story: &Story) -> String {
    format!("/stories/{}/points", story.slug.as_deref().unwrap_or_default())
}

/// The reader puts points into the goal that collects.
async fn put_in(app: &Application, reader: &User, story: &Story, points: u32) {
    app.post(points_of(story))
        .acting_as(reader)
        .form([("points", points.to_string())])
        .await
        .assert_redirect_to(format!("/stories/{}", story.slug.as_deref().unwrap_or_default()));
}

async fn balance(reader: &User, story: &Story) -> laravel::Result<u32> {
    PointEntry::balance(reader.id, story.writer_id).await
}

async fn collected(goal: &Goal) -> laravel::Result<u32> {
    Goal::find_or_fail(goal.id).await?.collected().await
}

async fn is_funded(goal: &Goal) -> laravel::Result<bool> {
    Ok(Goal::find_or_fail(goal.id).await?.funded_at.is_some())
}

/// Stripe, giving back whatever it is asked to.
fn stripe_giving_back() -> HttpFake {
    let refunds = |request: &Request| {
        let data = request.data();
        let text = |field: &str| data[field].as_str().unwrap_or_default().to_string();

        client::response().json(json!({
            "id": format!("re_share_{}", text("metadata[share_id]")),
            "object": "refund",
            "amount": text("amount").parse::<u32>().unwrap_or_default(),
            "charge": "ch_test",
            "created": laravel::now().timestamp().as_second(),
            "currency": "eur",
            "metadata": { "goal_id": text("metadata[goal_id]"), "share_id": text("metadata[share_id]") },
            "payment_intent": text("payment_intent"),
            "reason": null,
            "status": "succeeded",
        }))
    };

    client::fake()
        .with("api.stripe.com/v1/refunds*", refunds)
        .prevent_stray_requests()
}

#[laravel::test(app = taking_payments)]
async fn a_reader_sees_how_many_points_they_can_put_into_a_goal(app: Application) -> laravel::Result<()> {
    let (_, story) = story().await?;
    let extra = goal(&story, 1, "An extra chapter", 5000).await?;
    paid(&extra, 4550, "pi_before").await?;
    let reader = reader_with(7, &story, 60).await?;
    // Points with another writer are of no use here.
    create!(PointEntry::factory() { user: &reader }).await?;
    let slug = story.slug.clone().unwrap_or_default();

    app.get(format!("/stories/{slug}"))
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("points", 7);
    app.get(format!("/stories/{slug}"))
        .await
        .assert_inertia()
        .equals("points", 0);

    // 4.50 is left to fill, which takes four points.
    app.get(format!("{}/create", points_of(&story)))
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .component("stories/points/Create")
        .equals("story.title", "The Lighthouse")
        .equals("writer", "Ada Quill")
        .equals("goal.title", "An extra chapter")
        .equals("goal.collected", 4550)
        .equals("balance", 7)
        .equals("most", 4)
        .equals("name", "Ben Reader");

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_reader_puts_points_into_the_goal_that_collects(app: Application) -> laravel::Result<()> {
    let (_, story) = story().await?;
    let extra = goal(&story, 1, "An extra chapter", 5000).await?;
    let later = goal(&story, 2, "A side story", 3000).await?;
    let reader = reader_with(7, &story, 60).await?;
    let _http = client::fake().prevent_stray_requests();

    app.post(points_of(&story))
        .acting_as(&reader)
        .form([("points", "3")])
        .await
        .assert_redirect_to(format!("/stories/{}", story.slug.as_deref().unwrap_or_default()))
        .assert_session_has(
            "status",
            "Thank you! Your 3 points count for the chapter goal An extra chapter.",
        );

    let contribution = Contribution::query().first_or_fail().await?;

    assert_eq!(contribution.story_id, story.id);
    assert_eq!(contribution.user_id, Some(reader.id));
    assert_eq!(contribution.name.as_deref(), Some("Ben Reader"));
    assert_eq!(contribution.email, reader.email);
    assert_eq!(contribution.points, 3);
    assert_eq!(contribution.waiting, 0);
    assert_eq!(contribution.stripe_checkout_session_id, None);

    assert_eq!(collected(&extra).await?, 300);
    assert_eq!(collected(&later).await?, 0);
    assert_eq!(Goal::find_or_fail(extra.id).await?.collected_in_points().await?, 300);
    assert_eq!(balance(&reader, &story).await?, 4);

    app.assert_database_has(
        "point_entries",
        json!({
            "user_id": reader.id,
            "writer_id": story.writer_id,
            "kind": "spent",
            "amount": -3,
            "remaining": 0,
            "goal_id": extra.id,
        }),
    )
    .await;
    // Points are no money, so nothing is paid.
    app.assert_database_empty("payments").await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn the_points_that_run_out_first_are_used_first(app: Application) -> laravel::Result<()> {
    let (_, story) = story().await?;
    goal(&story, 1, "An extra chapter", 5000).await?;
    let reader = create!(User::factory() { name: "Ben Reader" }).await?;
    let mut newest = more_points(&reader, 5, &story, 80).await?;
    let mut oldest = more_points(&reader, 2, &story, 10).await?;
    let mut gone = more_points(&reader, 9, &story, -1).await?;

    put_in(&app, &reader, &story, 4).await;

    oldest.refresh().await?;
    newest.refresh().await?;
    gone.refresh().await?;

    assert_eq!(oldest.remaining, 0);
    assert_eq!(newest.remaining, 3);
    assert_eq!(gone.remaining, 9);
    assert_eq!(balance(&reader, &story).await?, 3);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn points_can_bring_a_goal_together(app: Application) -> laravel::Result<()> {
    let (_, story) = story().await?;
    let extra = goal(&story, 1, "An extra chapter", 1000).await?;
    let later = goal(&story, 2, "A side story", 3000).await?;
    paid(&extra, 600, "pi_before").await?;
    let reader = reader_with(6, &story, 60).await?;

    put_in(&app, &reader, &story, 4).await;

    assert!(is_funded(&extra).await?);
    assert_eq!(collected(&extra).await?, 1000);

    // The next goal collects, and takes the points that are left.
    put_in(&app, &reader, &story, 2).await;

    assert_eq!(collected(&later).await?, 200);
    assert_eq!(balance(&reader, &story).await?, 0);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_reader_cannot_put_in_more_points_than_they_have(app: Application) -> laravel::Result<()> {
    let (_, story) = story().await?;
    let extra = goal(&story, 1, "An extra chapter", 5000).await?;
    let reader = reader_with(3, &story, 60).await?;
    more_points(&reader, 9, &story, -1).await?;
    // Points with another writer do not count for this story.
    create!(PointEntry::factory() { user: &reader, amount: 20, remaining: 20_u32 }).await?;

    for points in ["4", "0", "-2", "2.5", ""] {
        app.post(points_of(&story))
            .acting_as(&reader)
            .from(&format!("{}/create", points_of(&story)))
            .form([("points", points)])
            .await
            .assert_invalid(&["points"]);
    }

    assert_eq!(collected(&extra).await?, 0);
    assert_eq!(balance(&reader, &story).await?, 3);
    app.assert_database_empty("contributions").await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn points_only_fill_what_is_left_of_a_goal(app: Application) -> laravel::Result<()> {
    let (_, story) = story().await?;
    let extra = goal(&story, 1, "An extra chapter", 1000).await?;
    goal(&story, 2, "A side story", 3000).await?;
    paid(&extra, 750, "pi_before").await?;
    let reader = reader_with(8, &story, 60).await?;

    // 2.50 is left, which takes two points and no more.
    app.post(points_of(&story))
        .acting_as(&reader)
        .from(&format!("{}/create", points_of(&story)))
        .form([("points", "3")])
        .await
        .assert_invalid(&["points"]);

    put_in(&app, &reader, &story, 2).await;

    assert_eq!(collected(&extra).await?, 950);
    assert!(!is_funded(&extra).await?);

    // Less than 1.00 is left now, so no point fits.
    app.get(format!("{}/create", points_of(&story)))
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("balance", 6)
        .equals("most", 0);
    app.post(points_of(&story))
        .acting_as(&reader)
        .from(&format!("{}/create", points_of(&story)))
        .form([("points", "1")])
        .await
        .assert_invalid(&["points"]);

    assert_eq!(balance(&reader, &story).await?, 6);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_reader_can_put_in_points_without_their_name(app: Application) -> laravel::Result<()> {
    let (_, story) = story().await?;
    let extra = goal(&story, 1, "An extra chapter", 5000).await?;
    let reader = reader_with(3, &story, 60).await?;

    app.post(points_of(&story))
        .acting_as(&reader)
        .form([("points", "1"), ("anonymous", "true")])
        .await
        .assert_session_has(
            "status",
            "Thank you! Your point counts for the chapter goal An extra chapter.",
        );

    let credits = Goal::find_or_fail(extra.id).await?.credits().await?;

    assert!(credits.names.is_empty());
    assert_eq!(credits.unnamed, 1);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn points_need_an_account_and_a_goal_that_collects(app: Application) -> laravel::Result<()> {
    let (_, story) = story().await?;
    let reader = reader_with(3, &story, 60).await?;

    app.get(format!("{}/create", points_of(&story)))
        .acting_as(&reader)
        .await
        .assert_not_found();
    app.post(points_of(&story))
        .acting_as(&reader)
        .form([("points", "1")])
        .await
        .assert_not_found();

    goal(&story, 1, "An extra chapter", 5000).await?;

    app.get(format!("{}/create", points_of(&story)))
        .await
        .assert_redirect_to("/login");
    app.post(points_of(&story))
        .form([("points", "1")])
        .await
        .assert_redirect_to("/login");

    assert_eq!(balance(&reader, &story).await?, 3);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_writer_sees_which_part_of_a_goal_came_as_points(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let extra = goal(&story, 1, "An extra chapter", 5000).await?;
    paid(&extra, 500, "pi_before").await?;
    let reader = reader_with(7, &story, 60).await?;

    put_in(&app, &reader, &story, 3).await;

    app.get(format!("/writing/stories/{}/goals", story.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("goals.0.collected", 800)
        .equals("goals.0.in_points", 300);

    // Money goes back as money, and points as points.
    app.get(format!(
        "/writing/stories/{}/goals/{}/cancellation/create",
        story.id, extra.id
    ))
    .acting_as(&user)
    .await
    .assert_inertia()
    .equals("contributions", 1)
    .equals("amount", 500)
    .equals("points", 3);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn points_go_back_to_the_reader_when_the_goal_is_cancelled(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let extra = goal(&story, 1, "An extra chapter", 5000).await?;
    paid(&extra, 500, "pi_before").await?;
    let reader = reader_with(7, &story, 20).await?;
    put_in(&app, &reader, &story, 3).await;
    let http = stripe_giving_back();
    let mail = mail::fake();
    app.freeze_second();

    app.post(format!("/writing/stories/{}/goals/{}/cancellation", story.id, extra.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/writing/stories/{}/goals", story.id));

    // Only the money is asked back from Stripe.
    assert_eq!(http.sent().len(), 1);
    app.assert_database_empty("contribution_shares").await;

    // The points count as new, so the reader has three months for them again.
    let returned = PointEntry::query()
        .filter(PointEntry::kind.eq(PointChange::Returned))
        .first_or_fail()
        .await?;

    assert_eq!(returned.user_id, reader.id);
    assert_eq!(returned.writer_id, story.writer_id);
    assert_eq!(returned.amount, 3);
    assert_eq!(returned.remaining, 3);
    assert_eq!(returned.goal_id, Some(extra.id));
    assert_eq!(returned.expires_at, Some(laravel::now().plus(3.months()).timestamp()));
    assert_eq!(balance(&reader, &story).await?, 7);

    mail.assert_queued_times::<PaymentRefunded>(1);
    mail.assert_queued_times::<PointsCameBack>(1);
    mail.assert_queued_where::<PointsCameBack>(|queued| {
        queued.has_to(&reader.email)
            && queued.subject() == "Your points for a chapter goal of Ada Quill are back"
            && queued.html().is_some_and(|html| {
                html.contains(
                    "Ada Quill cancelled the chapter goal An extra chapter of The Lighthouse, so the 3 points you put into it are yours again.",
                ) && html.contains("/points")
            })
    });

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn points_come_back_once(app: Application) -> laravel::Result<()> {
    let (_, story) = story().await?;
    goal(&story, 1, "An extra chapter", 5000).await?;
    let reader = reader_with(7, &story, 60).await?;
    put_in(&app, &reader, &story, 1).await;
    let share = Share::query().first_or_fail().await?;
    let mail = mail::fake();

    app.job(RefundShare { share_id: share.id }).await.assert_succeeded();
    app.job(RefundShare { share_id: share.id }).await.assert_succeeded();
    share.give_back().await?;

    assert_eq!(balance(&reader, &story).await?, 7);
    app.assert_database_count("point_entries", 3).await;
    mail.assert_queued_times::<PointsCameBack>(1);
    mail.assert_queued_where::<PointsCameBack>(|queued| {
        queued
            .html()
            .is_some_and(|html| html.contains("so the 1 point you put into it is yours again"))
    });

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_reader_sees_where_their_points_went(app: Application) -> laravel::Result<()> {
    let (_, story) = story().await?;
    let extra = goal(&story, 1, "An extra chapter", 5000).await?;
    let reader = reader_with(7, &story, 60).await?;
    app.travel(1.day());
    put_in(&app, &reader, &story, 3).await;
    app.travel(1.day());
    Share::query().first_or_fail().await?.give_back().await?;

    app.get("/points")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("writers.0.balance", 7)
        .has_count("writers.0.lines", 3)
        .equals("writers.0.lines.0.kind", "returned")
        .equals("writers.0.lines.0.amount", 3)
        .equals("writers.0.lines.0.goal", "An extra chapter")
        .equals("writers.0.lines.0.story", "The Lighthouse")
        .equals("writers.0.lines.1.kind", "spent")
        .equals("writers.0.lines.1.amount", -3)
        .equals("writers.0.lines.1.goal", extra.title)
        .equals("writers.0.lines.2.kind", "earned")
        .equals("writers.0.lines.2.goal", json!(null));

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_cancelled_goal_can_be_deleted_after_its_points_went_back(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let extra = goal(&story, 1, "An extra chapter", 5000).await?;
    let reader = reader_with(7, &story, 60).await?;
    put_in(&app, &reader, &story, 3).await;

    app.post(format!("/writing/stories/{}/goals/{}/cancellation", story.id, extra.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/writing/stories/{}/goals", story.id));
    app.delete(format!("/writing/stories/{}/goals/{}", story.id, extra.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/writing/stories/{}/goals", story.id))
        .assert_session_has("status", "The goal is deleted.");

    app.assert_database_empty("goals").await;
    assert_eq!(balance(&reader, &story).await?, 7);

    // The reader keeps the lines about the points, without the goal they were for.
    app.get("/points")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .has_count("writers.0.lines", 3)
        .equals("writers.0.lines.0.kind", "returned")
        .equals("writers.0.lines.0.goal", json!(null));

    Ok(())
}
