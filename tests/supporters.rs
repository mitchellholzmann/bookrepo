use app::models::{AccessGrant, Role, Tier, User, Writer};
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
async fn a_writer_sees_the_readers_they_gave_a_tier(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    app.freeze_second();
    let patron = create!(Tier::factory() { writer: &writer, name: "Patron" }).await?;
    let ada = create!(User::factory() { name: "Ada", email: "ada@example.com" }).await?;
    let ben = create!(User::factory() { name: "Ben" }).await?;
    let yesterday = laravel::now().minus(1.day()).timestamp();
    create!(AccessGrant::factory() { user: &ada, tier: &patron }).await?;
    create!(AccessGrant::factory() { user: &ben, tier: &patron, ends_at: Some(yesterday) }).await?;
    AccessGrant::factory().create().await?;

    app.get("/writing/supporters")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/supporters/Index")
        .has_count("supporters", 2)
        .equals("supporters.0.name", "Ben")
        .equals("supporters.0.ends_at", yesterday.to_string())
        .equals("supporters.0.ended", true)
        .equals("supporters.1.name", "Ada")
        .equals("supporters.1.email", "ada@example.com")
        .equals("supporters.1.tier", "Patron")
        .equals("supporters.1.ends_at", json!(null))
        .equals("supporters.1.ended", false);

    Ok(())
}

#[laravel::test]
async fn a_writer_picks_from_their_own_tiers(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    create!(Tier::factory() { writer: &writer, name: "Patron", level: 2 }).await?;
    create!(Tier::factory() { writer: &writer, name: "Reader", level: 1 }).await?;
    Tier::factory().create().await?;

    app.get("/writing/supporters/create")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/supporters/Create")
        .has_count("tiers", 2)
        .equals("tiers.0.name", "Reader")
        .equals("tiers.1.name", "Patron");

    Ok(())
}

#[laravel::test]
async fn a_writer_can_give_a_reader_a_tier(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    app.freeze_second();
    let patron = create!(Tier::factory() { writer: &writer, name: "Patron" }).await?;
    let ada = create!(User::factory() { name: "Ada", email: "ada@example.com" }).await?;
    let new_year = laravel::now().plus(30.days()).timestamp();

    app.post("/writing/supporters")
        .acting_as(&user)
        .form([
            ("email", "Ada@Example.com"),
            ("tier_id", &patron.id.to_string()),
            ("ends_at", &new_year.to_string()),
        ])
        .await
        .assert_redirect_to("/writing/supporters")
        .assert_session_has("status", "Ada now has the tier Patron.");

    let grant = ada.access_grants().sole().await?;

    assert_eq!(grant.tier_id, patron.id);
    assert_eq!(grant.ends_at, Some(new_year));

    Ok(())
}

#[laravel::test]
async fn giving_a_tier_again_replaces_the_tier_a_reader_has(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    let reader = create!(Tier::factory() { writer: &writer, name: "Reader", level: 1 }).await?;
    let patron = create!(Tier::factory() { writer: &writer, name: "Patron", level: 2 }).await?;
    let ada = create!(User::factory() { email: "ada@example.com" }).await?;
    let elsewhere = create!(AccessGrant::factory() { user: &ada }).await?;
    create!(AccessGrant::factory() {
        user: &ada,
        tier: &reader,
        ends_at: Some(laravel::now().minus(1.day()).timestamp()),
    })
    .await?;

    app.post("/writing/supporters")
        .acting_as(&user)
        .form([
            ("email", "ada@example.com"),
            ("tier_id", &patron.id.to_string()),
            ("ends_at", ""),
        ])
        .await
        .assert_redirect_to("/writing/supporters");

    let grant = writer.access_grants().sole().await?;

    assert_eq!(grant.user_id, ada.id);
    assert_eq!(grant.tier_id, patron.id);
    assert_eq!(grant.ends_at, None);
    app.assert_model_exists(&elsewhere).await;

    Ok(())
}

#[laravel::test]
async fn a_tier_is_given_to_a_reader_with_an_account_until_a_day_to_come(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    let patron = create!(Tier::factory() { writer: &writer }).await?;
    let of_another_writer = Tier::factory().create().await?;
    create!(User::factory() { email: "ada@example.com" }).await?;
    let yesterday = laravel::now().minus(1.day()).timestamp().to_string();

    let attempts = [
        ("nobody@example.com", patron.id, "", "email"),
        ("not an address", patron.id, "", "email"),
        ("ada@example.com", of_another_writer.id, "", "tier_id"),
        ("ada@example.com", patron.id, yesterday.as_str(), "ends_at"),
    ];

    for (email, tier, ends_at, field) in attempts {
        app.post("/writing/supporters")
            .acting_as(&user)
            .from("/writing/supporters/create")
            .form([("email", email), ("tier_id", &tier.to_string()), ("ends_at", ends_at)])
            .await
            .assert_invalid(&[field]);
    }

    app.assert_database_empty("access_grants").await;

    Ok(())
}

#[laravel::test]
async fn a_writer_can_take_a_tier_away(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    let patron = create!(Tier::factory() { writer: &writer, name: "Patron" }).await?;
    let ada = create!(User::factory() { name: "Ada" }).await?;
    let grant = create!(AccessGrant::factory() { user: &ada, tier: &patron }).await?;

    app.delete(format!("/writing/supporters/{}", grant.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/writing/supporters")
        .assert_session_has("status", "Ada no longer has the tier Patron.");

    app.assert_model_missing(&grant).await;

    Ok(())
}

#[laravel::test]
async fn a_writer_cannot_take_away_the_tier_of_another_writer(app: Application) -> laravel::Result<()> {
    let (user, _) = writer().await?;
    let grant = AccessGrant::factory().create().await?;

    app.delete(format!("/writing/supporters/{}", grant.id))
        .acting_as(&user)
        .await
        .assert_forbidden();

    app.assert_model_exists(&grant).await;

    Ok(())
}

#[laravel::test]
async fn deleting_a_tier_takes_it_away_from_its_readers(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    let patron = create!(Tier::factory() { writer: &writer }).await?;
    let grant = create!(AccessGrant::factory() { tier: &patron }).await?;

    app.delete(format!("/writing/tiers/{}", patron.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    app.assert_model_missing(&grant).await;

    Ok(())
}

#[laravel::test]
async fn readers_and_guests_cannot_open_the_supporters_of_a_writer(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;

    app.get("/writing/supporters")
        .acting_as(&reader)
        .await
        .assert_forbidden();
    app.get("/writing/supporters").await.assert_redirect_to("/login");

    Ok(())
}
