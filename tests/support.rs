use app::models::{Membership, Tier, User, Writer};
use laravel::http::client;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::Value;

fn taking_payments() -> Application {
    app::testing::configure()
        .with_envs([("STRIPE_KEY", "pk_test_example"), ("STRIPE_SECRET", "sk_test_example")])
        .create()
}

async fn tier_of(pen_name: &str, name: &str) -> laravel::Result<Tier> {
    let writer = create!(Writer::factory() { pen_name: pen_name }).await?;

    create!(Tier::factory() { writer: &writer, name: name }).await
}

/// A reader who pays for the tier Patron of Ada Quill. Stripe knows the membership as `sub_ben`.
async fn member() -> laravel::Result<(User, Tier, Membership)> {
    let reader = User::factory().create().await?;
    let tier = tier_of("Ada Quill", "Patron").await?;
    let membership = create!(Membership::factory() {
        user: &reader,
        tier: &tier,
        stripe_subscription_id: "sub_ben",
    })
    .await?;

    Ok((reader, tier, membership))
}

/// What Stripe answers when the subscription `sub_ben` is changed.
fn subscription(reader: &User, tier: &Tier, cancel_at_period_end: bool) -> Value {
    let now = laravel::now().timestamp().as_second();

    json!({
        "id": "sub_ben",
        "status": "active",
        "cancel_at_period_end": cancel_at_period_end,
        "ended_at": null,
        "metadata": { "user_id": reader.id.to_string(), "tier_id": tier.id.to_string() },
        "items": { "data": [{
            "id": "si_test",
            "current_period_start": now,
            "current_period_end": now + 20 * 86_400,
            "price": { "unit_amount": 500, "currency": "usd" },
        }] },
    })
}

#[laravel::test]
async fn a_reader_sees_their_memberships_with_the_running_ones_first(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let patron = tier_of("Ada Quill", "Patron").await?;
    let friend = tier_of("Cy Marlow", "Friend").await?;

    create!(Membership::factory() {
        user: &reader,
        tier: &friend,
        status: "canceled",
        ended_at: Some(laravel::now().minus(40.days()).timestamp()),
    })
    .await?;
    create!(Membership::factory() {
        user: &reader,
        tier: &patron,
        price: 750_u32,
        currency: "eur",
    })
    .await?;
    create!(Membership::factory() { user: &reader, tier: &friend, cancel_at_period_end: true }).await?;
    create!(Membership::factory() { user: &reader, tier: &friend, status: "past_due" }).await?;
    create!(Membership::factory() { user: &reader, tier: &friend, status: "incomplete_expired" }).await?;
    create!(Membership::factory() { tier: &patron }).await?;

    app.get("/support")
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .component("support/Index")
        .has_count("memberships", 4)
        .equals("memberships.0.state", "payment_failed")
        .equals("memberships.1.state", "stopping")
        .equals("memberships.2.state", "running")
        .equals("memberships.2.tier", "Patron")
        .equals("memberships.2.writer.pen_name", "Ada Quill")
        .equals("memberships.2.writer.slug", "ada-quill")
        .equals("memberships.2.price", 750)
        .equals("memberships.2.currency", "eur")
        .has("memberships.2.renews_at")
        .equals("memberships.3.state", "ended")
        .equals("memberships.3.tier", "Friend")
        .has("memberships.3.ended_at");

    Ok(())
}

#[laravel::test]
async fn the_support_page_is_for_readers_who_are_logged_in(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;

    app.get("/support").await.assert_redirect_to("/login");
    app.get("/support")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .has_count("memberships", 0);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_reader_stops_a_membership_and_keeps_the_tier_for_the_paid_time(app: Application) -> laravel::Result<()> {
    let (reader, tier, mut membership) = member().await?;
    let http = client::fake()
        .with(
            "api.stripe.com/v1/subscriptions/sub_ben",
            subscription(&reader, &tier, true),
        )
        .prevent_stray_requests();

    app.post(format!("/memberships/{}/cancellation", membership.id))
        .acting_as(&reader)
        .await
        .assert_redirect_to("/support")
        .assert_session_has(
            "status",
            "Your membership of Ada Quill is stopped. You keep the tier Patron until the time you paid for is over.",
        );

    http.assert_sent(|request| {
        request.url().ends_with("/v1/subscriptions/sub_ben")
            && String::from_utf8_lossy(request.body()) == "cancel_at_period_end=true"
    });

    membership.refresh().await?;
    assert!(membership.cancel_at_period_end);
    assert_eq!(membership.status, "active");
    assert_eq!(
        reader.tier_with(tier.writer_id).await?.map(|tier| tier.name).as_deref(),
        Some("Patron")
    );

    app.get("/support")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("memberships.0.state", "stopping");

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_reader_lets_a_stopped_membership_go_on(app: Application) -> laravel::Result<()> {
    let (reader, tier, mut membership) = member().await?;
    update!(membership {
        cancel_at_period_end: true
    })
    .await?;
    let http = client::fake()
        .with(
            "api.stripe.com/v1/subscriptions/sub_ben",
            subscription(&reader, &tier, false),
        )
        .prevent_stray_requests();

    app.delete(format!("/memberships/{}/cancellation", membership.id))
        .acting_as(&reader)
        .await
        .assert_redirect_to("/support")
        .assert_session_has("status", "Your membership of Ada Quill goes on.");

    http.assert_sent(|request| {
        request.url().ends_with("/v1/subscriptions/sub_ben")
            && String::from_utf8_lossy(request.body()) == "cancel_at_period_end=false"
    });

    membership.refresh().await?;
    assert!(!membership.cancel_at_period_end);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn only_a_running_membership_of_the_reader_can_be_stopped(app: Application) -> laravel::Result<()> {
    let (reader, tier, membership) = member().await?;
    let someone_else = User::factory().create().await?;
    let ended = create!(Membership::factory() {
        user: &reader,
        tier: &tier,
        status: "canceled",
        ended_at: Some(laravel::now().minus(2.days()).timestamp()),
    })
    .await?;
    let http = client::fake().prevent_stray_requests();

    let of_another_reader = format!("/memberships/{}/cancellation", membership.id);
    let that_ended = format!("/memberships/{}/cancellation", ended.id);

    app.post(&of_another_reader)
        .acting_as(&someone_else)
        .await
        .assert_forbidden();
    app.delete(&of_another_reader)
        .acting_as(&someone_else)
        .await
        .assert_forbidden();
    app.post(&that_ended).acting_as(&reader).await.assert_not_found();
    app.delete(&that_ended).acting_as(&reader).await.assert_not_found();

    http.assert_nothing_sent();
    app.assert_database_has(
        "memberships",
        json!({ "id": membership.id, "cancel_at_period_end": false }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn the_page_of_a_writer_knows_who_pays_for_a_membership(app: Application) -> laravel::Result<()> {
    let (reader, tier, _) = member().await?;
    let who_stopped_long_ago = User::factory().create().await?;
    create!(Membership::factory() { user: &who_stopped_long_ago, tier: &tier, status: "canceled" }).await?;

    app.get("/writers/ada-quill")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("member", true);
    app.get("/writers/ada-quill")
        .acting_as(&who_stopped_long_ago)
        .await
        .assert_inertia()
        .equals("member", false);
    app.get("/writers/ada-quill")
        .await
        .assert_inertia()
        .equals("member", false);

    Ok(())
}
