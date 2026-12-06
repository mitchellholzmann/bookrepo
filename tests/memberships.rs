use app::models::{AccessGrant, Membership, Role, Tier, User, Writer};
use laravel::http::client;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::Value;
use spatie_permission::HasRoles;

fn taking_payments() -> Application {
    app::testing::configure()
        .with_envs([("STRIPE_KEY", "pk_test_example"), ("STRIPE_SECRET", "sk_test_example")])
        .create()
}

/// A writer with a tier that costs 7.50 a month, and a reader.
async fn tier_and_reader() -> laravel::Result<(Writer, Tier, User)> {
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let tier = create!(Tier::factory() {
        writer: &writer,
        name: "Patron",
        level: 2,
        price: Some(750),
        currency: Some("eur".to_string()),
        points: 5_u32,
    })
    .await?;
    let reader = create!(User::factory() { name: "Ben Reader", email: "ben@example.com" }).await?;

    Ok((writer, tier, reader))
}

fn subscription(reader: &User, tier: &Tier) -> Value {
    let now = laravel::now().timestamp().as_second();

    json!({
        "id": "sub_test",
        "status": "active",
        "customer": "cus_test",
        "cancel_at_period_end": false,
        "ended_at": null,
        "metadata": { "user_id": reader.id.to_string(), "tier_id": tier.id.to_string() },
        "items": { "data": [{
            "id": "si_test",
            "current_period_start": now,
            "current_period_end": now + 30 * 86_400,
            "price": { "unit_amount": 750, "currency": "eur" },
        }] },
    })
}

fn body(request: &client::Request) -> String {
    String::from_utf8_lossy(request.body())
        .replace("%5B", "[")
        .replace("%5D", "]")
}

#[laravel::test(app = taking_payments)]
async fn the_writer_page_lists_the_tiers_a_reader_can_become_a_member_of(app: Application) -> laravel::Result<()> {
    let (writer, tier, reader) = tier_and_reader().await?;
    create!(Tier::factory() {
        writer: &writer,
        name: "Reader",
        level: 1,
        price: Some(300),
        currency: Some("eur".to_string()),
    })
    .await?;
    create!(Tier::factory() { writer: &writer, name: "Friends", level: 3 }).await?;
    create!(AccessGrant::factory() { user: &reader, tier: &tier }).await?;

    app.get("/writers/ada-quill")
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("tiers", 2)
        .equals("tiers.0.name", "Reader")
        .equals("tiers.0.price", 300)
        .equals("tiers.0.points", 0)
        .equals("tiers.1.id", tier.id)
        .equals("tiers.1.points", 5)
        .equals("tiers.1.currency", "eur")
        .equals("tier", json!(null));
    app.get("/writers/ada-quill")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("tier", "Patron")
        .equals("member", false);

    Ok(())
}

#[laravel::test]
async fn nothing_is_for_sale_while_the_site_takes_no_payments(app: Application) -> laravel::Result<()> {
    let (_, tier, reader) = tier_and_reader().await?;

    app.get("/writers/ada-quill")
        .await
        .assert_inertia()
        .has_count("tiers", 0);
    app.get(format!("/tiers/{}/membership/create", tier.id))
        .acting_as(&reader)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_reader_starts_the_checkout_for_a_tier(app: Application) -> laravel::Result<()> {
    let (_, mut tier, mut reader) = tier_and_reader().await?;
    let http = client::fake()
        .with("api.stripe.com/v1/customers", json!({ "id": "cus_test" }))
        .with("api.stripe.com/v1/products", json!({ "id": "prod_test" }))
        .with(
            "api.stripe.com/v1/checkout/sessions",
            json!({ "id": "cs_test_example", "mode": "subscription", "status": "open", "client_secret": "cs_secret_example", "customer": "cus_test", "subscription": null }),
        )
        .prevent_stray_requests();
    let address = format!("/tiers/{}/membership/create", tier.id);

    app.get(&address)
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .component("tiers/membership/Create")
        .equals("tier.name", "Patron")
        .equals("tier.price", 750)
        .equals("tier.currency", "eur")
        .equals("tier.points", 5)
        .equals("writer.slug", "ada-quill")
        .equals("stripe_key", "pk_test_example")
        .equals("client_secret", "cs_secret_example");

    reader.refresh().await?;
    tier.refresh().await?;
    assert_eq!(reader.stripe_customer_id.as_deref(), Some("cus_test"));
    assert_eq!(tier.stripe_product_id.as_deref(), Some("prod_test"));

    http.assert_sent(|request| {
        request.url().ends_with("/v1/customers")
            && request.has_header("authorization", "Bearer sk_test_example")
            && body(request).contains("email=ben%40example.com")
    });
    http.assert_sent(|request| {
        let body = body(request);

        request.url().ends_with("/v1/checkout/sessions")
            && body.contains("mode=subscription")
            && body.contains("ui_mode=embedded_page")
            && body.contains("customer=cus_test")
            && body.contains("line_items[0][price_data][product]=prod_test")
            && body.contains("line_items[0][price_data][unit_amount]=750")
            && body.contains("line_items[0][price_data][currency]=eur")
            && body.contains("line_items[0][price_data][recurring][interval]=month")
            && body.contains(&format!("subscription_data[metadata][user_id]={}", reader.id))
            && body.contains(&format!("subscription_data[metadata][tier_id]={}", tier.id))
            && body.contains(&format!(
                "%2Ftiers%2F{}%2Fmembership%3Fsession_id%3D%7BCHECKOUT_SESSION_ID%7D",
                tier.id
            ))
    });
    http.assert_sent_count(3);

    // The customer and the product at Stripe are made once.
    app.get(&address).acting_as(&reader).await.assert_ok();
    http.assert_sent_count(4);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn the_checkout_is_for_readers_who_are_logged_in_and_tiers_with_a_price(app: Application) -> laravel::Result<()> {
    let (writer, tier, reader) = tier_and_reader().await?;
    let by_hand = create!(Tier::factory() { writer: &writer, name: "Friends" }).await?;
    let http = client::fake().prevent_stray_requests();

    app.get(format!("/tiers/{}/membership/create", tier.id))
        .await
        .assert_redirect_to("/login");
    app.get(format!("/tiers/{}/membership/create", by_hand.id))
        .acting_as(&reader)
        .await
        .assert_not_found();

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_member_is_not_offered_a_second_membership_with_the_same_writer(app: Application) -> laravel::Result<()> {
    let (writer, tier, reader) = tier_and_reader().await?;
    let other = create!(Tier::factory() {
        writer: &writer,
        price: Some(300),
        currency: Some("eur".to_string()),
    })
    .await?;
    create!(Membership::factory() { user: &reader, tier: &tier }).await?;
    let http = client::fake().prevent_stray_requests();

    app.get(format!("/tiers/{}/membership/create", other.id))
        .acting_as(&reader)
        .await
        .assert_redirect_to("/writers/ada-quill")
        .assert_session_has("status", "You already are a member of Ada Quill.");

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_reader_who_comes_back_from_a_paid_checkout_is_a_member(app: Application) -> laravel::Result<()> {
    let (writer, tier, mut reader) = tier_and_reader().await?;
    update!(reader {
        stripe_customer_id: Some("cus_ben".to_string())
    })
    .await?;
    let _http = client::fake()
        .with(
            "api.stripe.com/v1/checkout/sessions/cs_test_paid*",
            json!({
                "id": "cs_test_example",
                "mode": "subscription",
                "status": "complete",
                "client_secret": null,
                "customer": "cus_ben",
                "subscription": subscription(&reader, &tier),
            }),
        )
        .prevent_stray_requests();

    app.get(format!("/tiers/{}/membership?session_id=cs_test_paid", tier.id))
        .acting_as(&reader)
        .await
        .assert_redirect_to("/writers/ada-quill")
        .assert_session_has(
            "status",
            "Thank you! You are now a member of Ada Quill with the tier Patron.",
        );

    app.assert_database_has(
        "memberships",
        json!({
            "user_id": reader.id,
            "tier_id": tier.id,
            "stripe_subscription_id": "sub_test",
            "status": "active",
            "price": 750,
            "currency": "eur",
        }),
    )
    .await;
    assert_eq!(
        reader.tier_with(writer.id).await?.map(|tier| tier.name).as_deref(),
        Some("Patron")
    );

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_checkout_that_is_not_finished_or_not_the_readers_own_gives_nothing(app: Application) -> laravel::Result<()> {
    let (_, tier, mut reader) = tier_and_reader().await?;
    update!(reader {
        stripe_customer_id: Some("cus_ben".to_string())
    })
    .await?;
    let http = client::fake()
        .with(
            "api.stripe.com/v1/checkout/sessions/cs_test_open*",
            json!({ "id": "cs_test_example", "mode": "subscription", "status": "open", "client_secret": "cs_secret_example", "customer": "cus_ben", "subscription": null }),
        )
        .with(
            "api.stripe.com/v1/checkout/sessions/cs_test_other*",
            json!({
                "id": "cs_test_example",
                "mode": "subscription",
                "status": "complete",
                "client_secret": null,
                "customer": "cus_someone_else",
                "subscription": subscription(&reader, &tier),
            }),
        )
        .with("api.stripe.com/v1/checkout/sessions/cs_test_unknown*", 404)
        .prevent_stray_requests();
    let back = |session: &str| format!("/tiers/{}/membership?session_id={session}", tier.id);

    app.get(back("cs_test_open"))
        .acting_as(&reader)
        .await
        .assert_redirect_to(format!("/tiers/{}/membership/create", tier.id));
    app.get(back("cs_test_other"))
        .acting_as(&reader)
        .await
        .assert_not_found();
    app.get(back("cs_test_unknown"))
        .acting_as(&reader)
        .await
        .assert_not_found();
    http.assert_sent_count(3);

    // An id that cannot be one of Stripe's is not asked for at all.
    app.get(back("..%2Fcustomers"))
        .acting_as(&reader)
        .await
        .assert_not_found();
    http.assert_sent_count(3);

    app.assert_database_empty("memberships").await;

    Ok(())
}

#[laravel::test]
async fn a_tier_that_is_paid_for_is_not_replaced_or_taken_away_by_hand(app: Application) -> laravel::Result<()> {
    let (writer, tier, reader) = tier_and_reader().await?;
    let owner = writer.user().first_or_fail().await?;
    owner.assign_role(Role::Writer).await?;
    let lower = create!(Tier::factory() { writer: &writer, name: "Reader", level: 1 }).await?;
    let membership = create!(Membership::factory() { user: &reader, tier: &tier }).await?;
    let paid = create!(AccessGrant::factory() {
        user: &reader,
        tier: &tier,
        membership_id: Some(membership.id),
        ends_at: Some(laravel::now().plus(20.days()).timestamp()),
    })
    .await?;

    app.post("/writing/supporters")
        .acting_as(&owner)
        .form([("email", "ben@example.com"), ("tier_id", &lower.id.to_string())])
        .await
        .assert_redirect();
    app.delete(format!("/writing/supporters/{}", paid.id))
        .acting_as(&owner)
        .await
        .assert_forbidden();

    app.assert_model_exists(&paid).await;
    app.assert_database_count("access_grants", 2).await;
    app.get("/writing/supporters")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .has_count("supporters", 2)
        .equals("supporters.0.paid", false)
        .equals("supporters.1.paid", true);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_tier_that_readers_paid_for_stays_and_takes_its_new_name_to_stripe(app: Application) -> laravel::Result<()> {
    let (writer, mut tier, reader) = tier_and_reader().await?;
    let owner = writer.user().first_or_fail().await?;
    owner.assign_role(Role::Writer).await?;
    update!(tier {
        stripe_product_id: Some("prod_test".to_string())
    })
    .await?;
    create!(Membership::factory() { user: &reader, tier: &tier, status: "canceled" }).await?;
    let http = client::fake()
        .with("api.stripe.com/v1/products/prod_test", json!({ "id": "prod_test" }))
        .prevent_stray_requests();

    app.delete(format!("/writing/tiers/{}", tier.id))
        .acting_as(&owner)
        .from(&format!("/writing/tiers/{}/edit", tier.id))
        .await
        .assert_invalid(&["tier"]);
    app.assert_model_exists(&tier).await;

    app.put(format!("/writing/tiers/{}", tier.id))
        .acting_as(&owner)
        .form([("name", "Keeper of the light"), ("price", "7.50")])
        .await
        .assert_redirect();
    http.assert_sent(|request| {
        request.url().ends_with("/v1/products/prod_test") && body(request).contains("name=Keeper+of+the+light")
    });

    app.put(format!("/writing/tiers/{}", tier.id))
        .acting_as(&owner)
        .form([("name", "Keeper of the light"), ("price", "9")])
        .await
        .assert_redirect();
    http.assert_sent_count(1);

    Ok(())
}
