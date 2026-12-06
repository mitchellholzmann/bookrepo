use app::models::{Role, Tier, User, Writer};
use laravel::model::create;
use laravel::testing::prelude::*;
use spatie_permission::HasRoles;

async fn writer() -> laravel::Result<(User, Writer)> {
    let user = User::factory().create().await?;
    user.assign_role(Role::Writer).await?;

    let writer = create!(Writer::factory() { user: &user }).await?;

    Ok((user, writer))
}

#[laravel::test]
async fn a_writer_sees_their_tiers_from_the_lowest_to_the_highest(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    create!(Tier::factory() { writer: &writer, name: "Patron", level: 2 }).await?;
    create!(Tier::factory() {
        writer: &writer,
        name: "Reader",
        description: "Read one chapter ahead.",
        level: 1,
    })
    .await?;
    Tier::factory().create().await?;

    app.get("/writing/tiers")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/tiers/Index")
        .has_count("tiers", 2)
        .equals("tiers.0.name", "Reader")
        .equals("tiers.0.description", "Read one chapter ahead.")
        .equals("tiers.1.name", "Patron")
        .equals("tiers.1.description", json!(null));

    Ok(())
}

#[laravel::test]
async fn a_new_tier_becomes_the_highest_tier(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    create!(Tier::factory() { writer: &writer, level: 4 }).await?;
    create!(Tier::factory() { level: 9 }).await?;

    app.get("/writing/tiers/create")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/tiers/Create");

    app.post("/writing/tiers")
        .acting_as(&user)
        .form([("name", "Patron"), ("description", "Read every chapter a week early.")])
        .await
        .assert_redirect_to("/writing/tiers")
        .assert_session_has("status", "Your tier is added.");

    app.assert_database_has(
        "tiers",
        json!({
            "writer_id": writer.id,
            "name": "Patron",
            "description": "Read every chapter a week early.",
            "level": 5,
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_tier_needs_a_name(app: Application) -> laravel::Result<()> {
    let (user, _) = writer().await?;

    app.post("/writing/tiers")
        .acting_as(&user)
        .from("/writing/tiers/create")
        .form([("name", "")])
        .await
        .assert_invalid(&["name"]);

    app.assert_database_empty("tiers").await;

    Ok(())
}

#[laravel::test]
async fn a_writer_can_change_their_tier(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    let mut tier = create!(Tier::factory() { writer: &writer, name: "Patron", level: 3 }).await?;

    app.get(format!("/writing/tiers/{}/edit", tier.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/tiers/Edit")
        .equals("tier.id", tier.id)
        .equals("tier.name", "Patron");

    app.put(format!("/writing/tiers/{}", tier.id))
        .acting_as(&user)
        .form([("name", "Keeper of the light"), ("description", "")])
        .await
        .assert_redirect_to("/writing/tiers")
        .assert_session_has("status", "Your tier is saved.");

    tier.refresh().await?;

    assert_eq!(tier.name, "Keeper of the light");
    assert_eq!(tier.description, None);
    assert_eq!(tier.level, 3);

    Ok(())
}

#[laravel::test]
async fn a_writer_cannot_change_the_tier_of_another_writer(app: Application) -> laravel::Result<()> {
    let (user, _) = writer().await?;
    let mut tier = create!(Tier::factory() { name: "Not yours" }).await?;

    app.get(format!("/writing/tiers/{}/edit", tier.id))
        .acting_as(&user)
        .await
        .assert_forbidden();
    app.put(format!("/writing/tiers/{}", tier.id))
        .acting_as(&user)
        .form([("name", "Stolen")])
        .await
        .assert_forbidden();
    app.delete(format!("/writing/tiers/{}", tier.id))
        .acting_as(&user)
        .await
        .assert_forbidden();

    tier.refresh().await?;

    assert_eq!(tier.name, "Not yours");

    Ok(())
}

#[laravel::test]
async fn a_writer_can_delete_their_tier(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    let tier = create!(Tier::factory() { writer: &writer }).await?;

    app.delete(format!("/writing/tiers/{}", tier.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/writing/tiers")
        .assert_session_has("status", "Your tier is deleted.");

    app.assert_model_missing(&tier).await;

    Ok(())
}

#[laravel::test]
async fn readers_cannot_open_the_tiers_of_a_writer(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;

    app.get("/writing/tiers").acting_as(&reader).await.assert_forbidden();
    app.post("/writing/tiers")
        .acting_as(&reader)
        .form([("name", "Patron")])
        .await
        .assert_forbidden();

    app.assert_database_empty("tiers").await;

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_the_login_page(app: Application) {
    app.get("/writing/tiers").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn a_writer_gives_a_tier_a_price_per_month(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;

    app.get("/writing/tiers/create")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("currency", "usd");
    app.post("/writing/tiers")
        .acting_as(&user)
        .form([("name", "Patron"), ("price", "7,50")])
        .await
        .assert_redirect_to("/writing/tiers");

    let mut tier = writer.tiers().first_or_fail().await?;
    assert_eq!(tier.price, Some(750));
    assert_eq!(tier.currency.as_deref(), Some("usd"));

    app.get("/writing/tiers")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("tiers.0.price", 750)
        .equals("tiers.0.currency", "usd");
    app.get(format!("/writing/tiers/{}/edit", tier.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("tier.price", 750)
        .equals("currency", "usd");

    app.put(format!("/writing/tiers/{}", tier.id))
        .acting_as(&user)
        .form([("name", "Patron"), ("price", "12")])
        .await
        .assert_redirect_to("/writing/tiers");

    tier.refresh().await?;
    assert_eq!(tier.price, Some(1200));

    Ok(())
}

#[laravel::test]
async fn a_writer_gives_a_tier_points_per_month(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;

    app.post("/writing/tiers")
        .acting_as(&user)
        .form([("name", "Patron"), ("price", "10"), ("points", "5")])
        .await
        .assert_redirect_to("/writing/tiers");

    let mut tier = writer.tiers().first_or_fail().await?;
    assert_eq!(tier.points, 5);

    app.get("/writing/tiers")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("tiers.0.points", 5);
    app.get(format!("/writing/tiers/{}/edit", tier.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("tier.points", 5);

    app.put(format!("/writing/tiers/{}", tier.id))
        .acting_as(&user)
        .form([("name", "Patron"), ("price", "10"), ("points", "8")])
        .await
        .assert_redirect_to("/writing/tiers");

    tier.refresh().await?;
    assert_eq!(tier.points, 8);

    Ok(())
}

#[laravel::test]
async fn a_tier_gives_no_points_unless_the_writer_says_so(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    let mut tier = create!(Tier::factory() { writer: &writer, name: "Patron", points: 5_u32 }).await?;

    app.post("/writing/tiers")
        .acting_as(&user)
        .form([("name", "Reader")])
        .await
        .assert_redirect_to("/writing/tiers");
    app.put(format!("/writing/tiers/{}", tier.id))
        .acting_as(&user)
        .form([("name", "Patron"), ("points", "")])
        .await
        .assert_redirect_to("/writing/tiers");

    tier.refresh().await?;
    assert_eq!(tier.points, 0);
    app.assert_database_has("tiers", json!({ "name": "Reader", "points": 0 }))
        .await;

    Ok(())
}

#[laravel::test]
async fn points_must_be_a_whole_number_within_limits(app: Application) -> laravel::Result<()> {
    let (user, _) = writer().await?;

    for points in ["many", "10000", "2.5", "-1"] {
        app.post("/writing/tiers")
            .acting_as(&user)
            .from("/writing/tiers/create")
            .form([("name", "Patron"), ("points", points)])
            .await
            .assert_invalid(&["points"]);
    }

    app.assert_database_empty("tiers").await;

    Ok(())
}

#[laravel::test]
async fn a_tier_without_a_price_is_only_given_by_hand(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    let mut tier = create!(Tier::factory() {
        writer: &writer,
        name: "Patron",
        price: Some(500),
        currency: Some("usd".to_string()),
    })
    .await?;

    app.put(format!("/writing/tiers/{}", tier.id))
        .acting_as(&user)
        .form([("name", "Patron"), ("price", "")])
        .await
        .assert_redirect_to("/writing/tiers");

    tier.refresh().await?;
    assert_eq!(tier.price, None);
    assert_eq!(tier.currency, None);

    app.get("/writing/tiers")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("tiers.0.price", json!(null));

    Ok(())
}

#[laravel::test]
async fn a_price_must_be_an_amount_within_limits(app: Application) -> laravel::Result<()> {
    let (user, _) = writer().await?;

    for price in ["five", "0.99", "10000", "7.505", "-3"] {
        app.post("/writing/tiers")
            .acting_as(&user)
            .from("/writing/tiers/create")
            .form([("name", "Patron"), ("price", price)])
            .await
            .assert_invalid(&["price"]);
    }

    app.assert_database_empty("tiers").await;

    Ok(())
}
