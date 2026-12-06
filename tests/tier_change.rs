use app::models::{Membership, Role, Tier, User, Writer};
use laravel::http::Method;
use laravel::http::client::{self, HttpFake, Request};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::Value;
use spatie_permission::HasRoles;

const DAY: i64 = 86_400;

fn taking_payments() -> Application {
    app::testing::configure()
        .with_envs([("STRIPE_KEY", "pk_test_example"), ("STRIPE_SECRET", "sk_test_example")])
        .create()
}

/// Ada Quill offers Reader, Patron and Friend. Ben pays 7.50 a month for Patron,
/// and the month he paid for is over in twenty days.
struct Scene {
    writer: Writer,
    reader_tier: Tier,
    patron: Tier,
    friend: Tier,
    ben: User,
    membership: Membership,
    month_end: i64,
}

async fn scene() -> laravel::Result<Scene> {
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let mut tiers = Vec::new();

    for (level, name, price) in [(1, "Reader", 300_u32), (2, "Patron", 750), (3, "Friend", 1500)] {
        tiers.push(
            create!(Tier::factory() {
                writer: &writer,
                name: name,
                level: level,
                price: Some(price),
                currency: Some("eur".to_string()),
                stripe_product_id: Some(format!("prod_{}", name.to_lowercase())),
                points: price / 150,
            })
            .await?,
        );
    }

    let [reader_tier, patron, friend] = tiers.try_into().expect("three tiers");
    let ben = User::factory().create().await?;
    let month_end = laravel::now().timestamp().as_second() + 20 * DAY;
    let membership = create!(Membership::factory() {
        user: &ben,
        tier: &patron,
        stripe_subscription_id: "sub_ben",
        price: 750_u32,
        currency: "eur",
    })
    .await?;

    Ok(Scene {
        writer,
        reader_tier,
        patron,
        friend,
        ben,
        membership,
        month_end,
    })
}

impl Scene {
    /// The subscription of Ben the way Stripe gives it, at a price and with the tiers that are written on it.
    fn subscription(&self, price: u32, period: (i64, i64), tiers: Value) -> Value {
        let mut metadata = tiers;
        metadata["user_id"] = json!(self.ben.id.to_string());

        json!({
            "id": "sub_ben",
            "status": "active",
            "cancel_at_period_end": false,
            "ended_at": null,
            "metadata": metadata,
            "items": { "data": [{
                "id": "si_ben",
                "current_period_start": period.0,
                "current_period_end": period.1,
                "price": { "unit_amount": price, "currency": "eur" },
            }] },
        })
    }

    fn this_month(&self) -> (i64, i64) {
        (self.month_end - 30 * DAY, self.month_end)
    }

    fn address(&self) -> String {
        format!("/memberships/{}/tier", self.membership.id)
    }
}

/// Stripe answers a question about the subscription with `before` and a change of it with `after`.
fn stripe(before: Value, after: impl Into<Option<Value>>) -> HttpFake {
    let after = after.into();

    client::fake()
        .with(
            "api.stripe.com/v1/subscriptions/sub_ben",
            move |request: &Request| match (request.method() == Method::GET, &after) {
                (true, _) => client::response().json(before.clone()),
                (false, Some(after)) => client::response().json(after.clone()),
                (false, None) => client::response()
                    .status(402)
                    .json(json!({ "error": { "type": "card_error", "code": "card_declined" } })),
            },
        )
        .prevent_stray_requests()
}

fn changed(request: &Request, field: &str) -> String {
    request.data()[field].as_str().unwrap_or("missing").to_string()
}

#[laravel::test(app = taking_payments)]
async fn a_member_sees_the_tiers_they_can_change_to(app: Application) -> laravel::Result<()> {
    let scene = scene().await?;
    create!(Tier::factory() { writer: &scene.writer, name: "By hand only", level: 4 }).await?;
    create!(Tier::factory() { name: "Of another writer", price: Some(500_u32), currency: Some("eur".to_string()) })
        .await?;

    app.get(format!("{}/edit", scene.address()))
        .acting_as(&scene.ben)
        .await
        .assert_ok()
        .assert_inertia()
        .component("memberships/tier/Edit")
        .equals("writer.pen_name", "Ada Quill")
        .has("membership.renews_at")
        .has_count("tiers", 3)
        .equals("tiers.0.name", "Reader")
        .equals("tiers.0.standing", "lower")
        .equals("tiers.0.price", 300)
        .equals("tiers.0.points", 2)
        .equals("tiers.1.standing", "current")
        .equals("tiers.2.id", scene.friend.id)
        .equals("tiers.2.standing", "higher")
        .equals("tiers.2.currency", "eur")
        .equals("tiers.2.points", 10);

    app.get("/support")
        .acting_as(&scene.ben)
        .await
        .assert_inertia()
        .equals("memberships.0.next_tier", json!(null));

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn going_up_counts_at_once_and_starts_a_new_paid_month(app: Application) -> laravel::Result<()> {
    let mut scene = scene().await?;
    let now = laravel::now().timestamp().as_second();
    let http = stripe(
        scene.subscription(
            750,
            scene.this_month(),
            json!({ "tier_id": scene.patron.id.to_string() }),
        ),
        scene.subscription(
            1500,
            (now, now + 30 * DAY),
            json!({ "tier_id": scene.friend.id.to_string() }),
        ),
    );

    app.put(scene.address())
        .acting_as(&scene.ben)
        .form([("tier_id", scene.friend.id.to_string())])
        .await
        .assert_redirect_to("/support")
        .assert_session_has(
            "status",
            "You now have the tier Friend of Ada Quill. A new paid month started today.",
        );

    http.assert_sent(|request| {
        request.method() == Method::POST
            && changed(request, "items[0][id]") == "si_ben"
            && changed(request, "items[0][price_data][product]") == "prod_friend"
            && changed(request, "items[0][price_data][unit_amount]") == "1500"
            && changed(request, "items[0][price_data][currency]") == "eur"
            && changed(request, "metadata[tier_id]") == scene.friend.id.to_string()
            && changed(request, "metadata[next_tier_id]").is_empty()
            && changed(request, "proration_behavior") == "always_invoice"
            && changed(request, "billing_cycle_anchor[type]") == "now"
            && changed(request, "payment_behavior") == "error_if_incomplete"
    });

    scene.membership.refresh().await?;
    assert_eq!(scene.membership.tier_id, scene.friend.id);
    assert_eq!(scene.membership.price, 1500);
    assert_eq!(scene.membership.next_tier_id, None);
    assert_eq!(
        scene
            .ben
            .tier_with(scene.writer.id)
            .await?
            .map(|tier| tier.name)
            .as_deref(),
        Some("Friend")
    );

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn going_up_changes_nothing_when_the_payment_does_not_come_through(app: Application) -> laravel::Result<()> {
    let mut scene = scene().await?;
    let _http = stripe(
        scene.subscription(
            750,
            scene.this_month(),
            json!({ "tier_id": scene.patron.id.to_string() }),
        ),
        None,
    );

    app.put(scene.address())
        .acting_as(&scene.ben)
        .from(&format!("{}/edit", scene.address()))
        .form([("tier_id", scene.friend.id.to_string())])
        .await
        .assert_invalid(&["tier_id"]);

    scene.membership.refresh().await?;
    assert_eq!(scene.membership.tier_id, scene.patron.id);
    assert_eq!(scene.membership.price, 750);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn going_down_waits_until_the_paid_month_is_over(app: Application) -> laravel::Result<()> {
    let mut scene = scene().await?;
    let waiting = json!({
        "tier_id": scene.patron.id.to_string(),
        "next_tier_id": scene.reader_tier.id.to_string(),
        "next_tier_from": scene.month_end.to_string(),
        "tier_price": "750",
    });
    let http = stripe(
        scene.subscription(
            750,
            scene.this_month(),
            json!({ "tier_id": scene.patron.id.to_string() }),
        ),
        scene.subscription(300, scene.this_month(), waiting.clone()),
    );

    app.put(scene.address())
        .acting_as(&scene.ben)
        .form([("tier_id", scene.reader_tier.id.to_string())])
        .await
        .assert_redirect_to("/support")
        .assert_session_has(
            "status",
            "Your membership of Ada Quill changes to the tier Reader when the month you paid for is over. Until then you keep the tier Patron.",
        );

    http.assert_sent(|request| {
        request.method() == Method::POST
            && changed(request, "items[0][price_data][product]") == "prod_reader"
            && changed(request, "items[0][price_data][unit_amount]") == "300"
            && changed(request, "metadata[tier_id]") == scene.patron.id.to_string()
            && changed(request, "metadata[next_tier_id]") == scene.reader_tier.id.to_string()
            && changed(request, "metadata[next_tier_from]") == scene.month_end.to_string()
            && changed(request, "metadata[tier_price]") == "750"
            && changed(request, "proration_behavior") == "none"
            && changed(request, "billing_cycle_anchor[type]") == "missing"
    });

    scene.membership.refresh().await?;
    assert_eq!(scene.membership.tier_id, scene.patron.id);
    assert_eq!(scene.membership.next_tier_id, Some(scene.reader_tier.id));
    assert_eq!(scene.membership.price, 300);
    assert_eq!(
        scene
            .ben
            .tier_with(scene.writer.id)
            .await?
            .map(|tier| tier.name)
            .as_deref(),
        Some("Patron")
    );

    app.get("/support")
        .acting_as(&scene.ben)
        .await
        .assert_inertia()
        .equals("memberships.0.tier", "Patron")
        .equals("memberships.0.next_tier", "Reader")
        .equals("memberships.0.price", 300);
    app.get(format!("{}/edit", scene.address()))
        .acting_as(&scene.ben)
        .await
        .assert_inertia()
        .equals("tiers.0.standing", "next")
        .equals("tiers.1.standing", "current");

    // Stripe reports the next month. The lower tier is now the one Ben has.
    let next_month = (scene.month_end, scene.month_end + 30 * DAY);
    Membership::sync(&serde_json::from_value(scene.subscription(300, next_month, waiting))?).await?;

    scene.membership.refresh().await?;
    assert_eq!(scene.membership.tier_id, scene.reader_tier.id);
    assert_eq!(scene.membership.next_tier_id, None);
    assert_eq!(
        scene
            .ben
            .tier_with(scene.writer.id)
            .await?
            .map(|tier| tier.name)
            .as_deref(),
        Some("Reader")
    );

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_member_who_is_going_down_can_keep_their_tier_at_the_price_they_paid(
    app: Application,
) -> laravel::Result<()> {
    let mut scene = scene().await?;
    update!(scene.membership {
        next_tier_id: Some(scene.reader_tier.id),
        price: 300_u32,
    })
    .await?;
    // Ada asks more for Patron by now. Ben paid 7.50 and keeps that price.
    update!(scene.patron { price: Some(900_u32) }).await?;
    let http = stripe(
        scene.subscription(
            300,
            scene.this_month(),
            json!({
                "tier_id": scene.patron.id.to_string(),
                "next_tier_id": scene.reader_tier.id.to_string(),
                "next_tier_from": scene.month_end.to_string(),
                "tier_price": "750",
            }),
        ),
        scene.subscription(
            750,
            scene.this_month(),
            json!({ "tier_id": scene.patron.id.to_string() }),
        ),
    );

    app.put(scene.address())
        .acting_as(&scene.ben)
        .form([("tier_id", scene.patron.id.to_string())])
        .await
        .assert_redirect_to("/support")
        .assert_session_has("status", "You keep the tier Patron of Ada Quill.");

    http.assert_sent(|request| {
        request.method() == Method::POST
            && changed(request, "items[0][price_data][product]") == "prod_patron"
            && changed(request, "items[0][price_data][unit_amount]") == "750"
            && changed(request, "metadata[tier_id]") == scene.patron.id.to_string()
            && changed(request, "metadata[next_tier_id]").is_empty()
            && changed(request, "metadata[next_tier_from]").is_empty()
            && changed(request, "metadata[tier_price]").is_empty()
            && changed(request, "proration_behavior") == "none"
    });

    scene.membership.refresh().await?;
    assert_eq!(scene.membership.next_tier_id, None);
    assert_eq!(scene.membership.price, 750);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_tier_change_is_for_the_member_and_only_while_the_membership_runs(app: Application) -> laravel::Result<()> {
    let mut scene = scene().await?;
    let someone_else = User::factory().create().await?;
    let of_another_writer =
        create!(Tier::factory() { price: Some(500_u32), currency: Some("eur".to_string()) }).await?;
    let by_hand_only = create!(Tier::factory() { writer: &scene.writer, name: "By hand only", level: 4 }).await?;
    let http = client::fake().prevent_stray_requests();
    let edit = format!("{}/edit", scene.address());

    app.get(&edit).await.assert_redirect_to("/login");
    app.get(&edit).acting_as(&someone_else).await.assert_forbidden();
    app.put(scene.address())
        .acting_as(&someone_else)
        .form([("tier_id", scene.friend.id.to_string())])
        .await
        .assert_forbidden();

    for tier in [&of_another_writer, &by_hand_only, &scene.patron] {
        app.put(scene.address())
            .acting_as(&scene.ben)
            .from(&edit)
            .form([("tier_id", tier.id.to_string())])
            .await
            .assert_invalid(&["tier_id"]);
    }

    update!(scene.membership { cancel_at_period_end: true }).await?;

    app.get(&edit).acting_as(&scene.ben).await.assert_not_found();
    app.put(scene.address())
        .acting_as(&scene.ben)
        .form([("tier_id", scene.friend.id.to_string())])
        .await
        .assert_not_found();

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_tier_that_a_member_goes_to_later_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let mut scene = scene().await?;
    let owner = scene.writer.user().first_or_fail().await?;
    owner.assign_role(Role::Writer).await?;
    update!(scene.membership { next_tier_id: Some(scene.reader_tier.id) }).await?;

    app.delete(format!("/writing/tiers/{}", scene.reader_tier.id))
        .acting_as(&owner)
        .from(&format!("/writing/tiers/{}/edit", scene.reader_tier.id))
        .await
        .assert_invalid(&["tier"]);
    app.assert_model_exists(&scene.reader_tier).await;

    Ok(())
}
