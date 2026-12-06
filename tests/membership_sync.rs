use std::collections::BTreeMap;

use app::jobs::SyncMembership;
use app::models::{AccessGrant, Membership, Tier, User};
use app::support::stripe::{CheckoutSession, Subscription};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;
use spatie_laravel_stripe_webhooks::webhook_client::WebhookCall;

const DAY: i64 = 86_400;

async fn reader_and_tier() -> laravel::Result<(User, Tier)> {
    Ok((User::factory().create().await?, Tier::factory().create().await?))
}

/// What Stripe says about a subscription whose paid month started `started` days ago.
fn subscription(reader: &User, tier: &Tier, status: &str, started: i64) -> Value {
    let start = laravel::now().timestamp().as_second() - started * DAY;

    json!({
        "id": "sub_test",
        "status": status,
        "customer": "cus_test",
        "cancel_at_period_end": false,
        "ended_at": null,
        "metadata": { "user_id": reader.id.to_string(), "tier_id": tier.id.to_string() },
        "items": { "data": [{
            "id": "si_test",
            "current_period_start": start,
            "current_period_end": start + 30 * DAY,
            "price": { "unit_amount": 500, "currency": "eur" },
        }] },
    })
}

async fn sync(subscription: Value) -> laravel::Result<Option<Membership>> {
    Membership::sync(&serde_json::from_value::<Subscription>(subscription)?).await
}

async fn access_ends_in_days(membership: &Membership) -> laravel::Result<i64> {
    let grant = AccessGrant::query()
        .filter(AccessGrant::membership_id.eq(membership.id))
        .first_or_fail()
        .await?;
    let ends_at: Timestamp = grant.ends_at.expect("a membership gives a tier until a moment");

    Ok((ends_at.as_second() - laravel::now().timestamp().as_second()) / DAY)
}

#[laravel::test]
async fn a_paid_subscription_gives_the_reader_the_tier(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let (reader, tier) = reader_and_tier().await?;

    let membership = sync(subscription(&reader, &tier, "active", 0))
        .await?
        .expect("a membership");

    assert_eq!(membership.user_id, reader.id);
    assert_eq!(membership.tier_id, tier.id);
    assert_eq!(membership.status, "active");
    assert_eq!(membership.price, 500);
    assert_eq!(membership.currency, "eur");
    assert!(!membership.cancel_at_period_end);
    // The paid month and a few days for Stripe to collect the next payment.
    assert_eq!(access_ends_in_days(&membership).await?, 33);
    assert_eq!(
        reader.tier_with(tier.writer_id).await?.map(|tier| tier.id),
        Some(tier.id)
    );

    Ok(())
}

#[laravel::test]
async fn what_stripe_reports_later_changes_the_same_membership(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let (reader, tier) = reader_and_tier().await?;
    sync(subscription(&reader, &tier, "active", 31)).await?;

    let mut renewed = subscription(&reader, &tier, "active", 1);
    renewed["cancel_at_period_end"] = json!(true);
    let membership = sync(renewed).await?.expect("a membership");

    assert!(membership.cancel_at_period_end);
    assert_eq!(access_ends_in_days(&membership).await?, 32);
    app.assert_database_count("memberships", 1).await;
    app.assert_database_count("access_grants", 1).await;

    Ok(())
}

#[laravel::test]
async fn a_failed_payment_leaves_the_reader_a_few_days(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let (reader, tier) = reader_and_tier().await?;

    let membership = sync(subscription(&reader, &tier, "past_due", 1))
        .await?
        .expect("a membership");

    assert_eq!(membership.status, "past_due");
    assert_eq!(access_ends_in_days(&membership).await?, 2);

    let membership = sync(subscription(&reader, &tier, "past_due", 4))
        .await?
        .expect("a membership");

    assert!(access_ends_in_days(&membership).await? < 0);
    assert_eq!(reader.tier_with(tier.writer_id).await?.map(|tier| tier.id), None);

    Ok(())
}

#[laravel::test]
async fn a_subscription_that_ended_takes_the_tier_away(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let (reader, tier) = reader_and_tier().await?;
    sync(subscription(&reader, &tier, "active", 10)).await?;

    let mut ended = subscription(&reader, &tier, "canceled", 10);
    ended["ended_at"] = json!(laravel::now().timestamp().as_second());
    let membership = sync(ended).await?.expect("a membership");

    assert_eq!(membership.status, "canceled");
    assert_eq!(membership.ended_at, Some(laravel::now().timestamp()));
    assert_eq!(reader.tier_with(tier.writer_id).await?.map(|tier| tier.id), None);

    Ok(())
}

#[laravel::test]
async fn a_checkout_that_was_never_paid_gives_nothing(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let (reader, tier) = reader_and_tier().await?;

    sync(subscription(&reader, &tier, "incomplete", 0)).await?;

    assert_eq!(reader.tier_with(tier.writer_id).await?.map(|tier| tier.id), None);

    Ok(())
}

#[laravel::test]
async fn a_subscription_that_this_site_did_not_start_is_left_alone(app: Application) -> laravel::Result<()> {
    let (reader, tier) = reader_and_tier().await?;
    let mut foreign = subscription(&reader, &tier, "active", 0);
    foreign["metadata"] = json!({});
    let mut stale = subscription(&reader, &tier, "active", 0);
    stale["metadata"]["tier_id"] = json!("999999");

    assert!(sync(foreign).await?.is_none());
    assert!(sync(stale).await?.is_none());

    app.assert_database_empty("memberships").await;
    app.assert_database_empty("access_grants").await;

    Ok(())
}

#[laravel::test]
async fn an_event_from_stripe_about_a_subscription_is_taken_over(app: Application) -> laravel::Result<()> {
    let (reader, tier) = reader_and_tier().await?;
    let event = json!({
        "id": "evt_test",
        "type": "customer.subscription.updated",
        "data": { "object": subscription(&reader, &tier, "active", 0) },
    });
    let moment = laravel::now().timestamp().to_string();

    app.job(SyncMembership {
        webhook_call: WebhookCall {
            id: 1,
            name: "stripe".into(),
            url: "http://localhost/api/stripe/webhook".into(),
            headers: BTreeMap::new(),
            payload: event,
            attachments: None,
            exception: None,
            created_at: moment.clone(),
            updated_at: moment,
        },
    })
    .await
    .assert_succeeded();

    app.assert_database_has(
        "memberships",
        json!({ "user_id": reader.id, "tier_id": tier.id, "stripe_subscription_id": "sub_test" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_lower_tier_that_waits_starts_when_the_paid_month_is_over(_app: Application) -> laravel::Result<()> {
    let (reader, tier) = reader_and_tier().await?;
    let lower = Tier::factory().create().await?;
    let waiting = |started: i64, month_end: i64| {
        let mut subscription = subscription(&reader, &tier, "active", started);
        subscription["metadata"]["next_tier_id"] = json!(lower.id.to_string());
        subscription["metadata"]["next_tier_from"] = json!(month_end.to_string());
        subscription
    };
    let now = laravel::now().timestamp().as_second();
    let grant_of = |membership: &Membership| AccessGrant::query().filter(AccessGrant::membership_id.eq(membership.id));

    let membership = sync(waiting(10, now + 20 * DAY)).await?.expect("a membership");

    assert_eq!(membership.tier_id, tier.id);
    assert_eq!(membership.next_tier_id, Some(lower.id));
    assert_eq!(grant_of(&membership).first_or_fail().await?.tier_id, tier.id);

    // The next month started at the moment the last one ended.
    let membership = sync(waiting(0, now)).await?.expect("the same membership");

    assert_eq!(membership.tier_id, lower.id);
    assert_eq!(membership.next_tier_id, None);
    assert_eq!(grant_of(&membership).first_or_fail().await?.tier_id, lower.id);
    assert_eq!(Membership::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_next_tier_that_no_longer_exists_is_left_out(_app: Application) -> laravel::Result<()> {
    let (reader, tier) = reader_and_tier().await?;
    let mut subscription = subscription(&reader, &tier, "active", 0);
    subscription["metadata"]["next_tier_id"] = json!("999999");
    subscription["metadata"]["next_tier_from"] = json!("0");

    let membership = sync(subscription).await?.expect("a membership");

    assert_eq!(membership.tier_id, tier.id);
    assert_eq!(membership.next_tier_id, None);

    Ok(())
}

/// The two files hold what Stripe answered in a test account, with the ids replaced.
#[test]
fn the_answers_stripe_really_gives_are_understood() -> Result<(), serde_json::Error> {
    let subscription: Subscription = serde_json::from_str(include_str!("fixtures/stripe/subscription.json"))?;
    let item = &subscription.items.data[0];

    assert_eq!(subscription.id, "sub_test");
    assert_eq!(subscription.status, "active");
    assert_eq!(subscription.metadata.tier_id.as_deref(), Some("1"));
    assert_eq!(item.price.unit_amount, 500);
    assert_eq!(item.price.currency, "eur");
    assert!(item.current_period_end > item.current_period_start);

    let checkout: CheckoutSession = serde_json::from_str(include_str!("fixtures/stripe/checkout_session.json"))?;

    assert_eq!(checkout.status, "open");
    assert!(checkout.client_secret.is_some());
    assert!(checkout.subscription.is_none());

    Ok(())
}
