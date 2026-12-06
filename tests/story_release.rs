use app::models::{ReleaseMode, Role, Story, Tier, User, Writer};
use laravel::db::{self, col};
use laravel::model::create;
use laravel::testing::prelude::*;
use spatie_permission::HasRoles;

async fn story() -> laravel::Result<(User, Writer, Story)> {
    let user = User::factory().create().await?;
    user.assign_role(Role::Writer).await?;

    let writer = create!(Writer::factory() { user: &user }).await?;
    let story = create!(Story::factory() { writer: &writer }).await?;

    Ok((user, writer, story))
}

async fn wait_of(story: &Story, tier: &Tier) -> laravel::Result<Option<u32>> {
    db::table("tier_waits")
        .filter(col("story_id").eq(story.id) & col("tier_id").eq(tier.id))
        .value("wait")
        .await
}

#[laravel::test]
async fn a_writer_sees_how_their_story_opens_to_readers(app: Application) -> laravel::Result<()> {
    let (user, writer, _) = story().await?;
    let story = create!(Story::factory() {
        writer: &writer,
        title: "The Lighthouse",
        release_mode: ReleaseMode::ByDays,
        public_wait: 14u32,
    })
    .await?;
    let patron = create!(Tier::factory() { writer: &writer, name: "Patron", level: 2 }).await?;
    let reader = create!(Tier::factory() { writer: &writer, name: "Reader", level: 1 }).await?;
    let keeper = create!(Tier::factory() { writer: &writer, name: "Keeper", level: 3 }).await?;
    Tier::factory().create().await?;
    story.set_tier_waits(&[(reader.id, 7), (keeper.id, 0)]).await?;

    app.get(format!("/writing/stories/{}/release/edit", story.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/stories/release/Edit")
        .equals("story.title", "The Lighthouse")
        .equals("story.mode", "by_days")
        .equals("story.public_wait", 14)
        .has_count("tiers", 3)
        .equals("tiers.0.name", "Reader")
        .equals("tiers.0.wait", 7)
        .equals("tiers.1.id", patron.id)
        .equals("tiers.1.wait", 7)
        .equals("tiers.2.name", "Keeper")
        .equals("tiers.2.wait", 0);

    Ok(())
}

#[laravel::test]
async fn a_writer_can_let_supporters_read_sooner(app: Application) -> laravel::Result<()> {
    let (user, writer, mut story) = story().await?;
    let reader = create!(Tier::factory() { writer: &writer, level: 1 }).await?;
    let patron = create!(Tier::factory() { writer: &writer, level: 2 }).await?;
    let of_another_writer = Tier::factory().create().await?;

    app.put(format!("/writing/stories/{}/release", story.id))
        .acting_as(&user)
        .json(json!({
            "mode": "by_chapters",
            "public_wait": 5,
            "tiers": [
                { "id": patron.id, "wait": 0 },
                { "id": reader.id, "wait": 3 },
                { "id": of_another_writer.id, "wait": 1 },
            ],
        }))
        .await
        .assert_redirect_to(format!("/writing/stories/{}", story.id))
        .assert_session_has("status", "The early access of your story is saved.");

    story.refresh().await?;

    assert_eq!(story.release_mode, ReleaseMode::ByChapters);
    assert_eq!(story.public_wait, 5);
    assert_eq!(wait_of(&story, &reader).await?, Some(3));
    assert_eq!(wait_of(&story, &patron).await?, Some(0));
    assert_eq!(wait_of(&story, &of_another_writer).await?, None);

    Ok(())
}

#[laravel::test]
async fn a_tier_cannot_wait_longer_than_a_lower_tier(app: Application) -> laravel::Result<()> {
    let (user, writer, mut story) = story().await?;
    let reader = create!(Tier::factory() { writer: &writer, level: 1 }).await?;
    let patron = create!(Tier::factory() { writer: &writer, level: 2 }).await?;

    app.put(format!("/writing/stories/{}/release", story.id))
        .acting_as(&user)
        .from(&format!("/writing/stories/{}/release/edit", story.id))
        .json(json!({
            "mode": "by_days",
            "public_wait": 7,
            "tiers": [{ "id": reader.id, "wait": 2 }, { "id": patron.id, "wait": 3 }],
        }))
        .await
        .assert_invalid(&["tiers.1.wait"]);
    app.put(format!("/writing/stories/{}/release", story.id))
        .acting_as(&user)
        .from(&format!("/writing/stories/{}/release/edit", story.id))
        .json(json!({
            "mode": "by_days",
            "public_wait": 1,
            "tiers": [{ "id": reader.id, "wait": 2 }],
        }))
        .await
        .assert_invalid(&["tiers.0.wait"]);

    story.refresh().await?;

    assert_eq!(story.release_mode, ReleaseMode::Open);
    app.assert_database_empty("tier_waits").await;

    Ok(())
}

#[laravel::test]
async fn opening_a_story_to_everyone_keeps_the_waits_for_later(app: Application) -> laravel::Result<()> {
    let (user, writer, _) = story().await?;
    let mut story = create!(Story::factory() {
        writer: &writer,
        release_mode: ReleaseMode::ByDays,
        public_wait: 14u32,
    })
    .await?;
    let patron = create!(Tier::factory() { writer: &writer }).await?;
    story.set_tier_waits(&[(patron.id, 2)]).await?;

    app.put(format!("/writing/stories/{}/release", story.id))
        .acting_as(&user)
        .json(json!({ "mode": "open" }))
        .await
        .assert_redirect();

    story.refresh().await?;

    assert_eq!(story.release_mode, ReleaseMode::Open);
    assert_eq!(story.public_wait, 14);
    assert_eq!(wait_of(&story, &patron).await?, Some(2));

    Ok(())
}

#[laravel::test]
async fn a_writer_cannot_change_how_the_story_of_another_writer_opens(app: Application) -> laravel::Result<()> {
    let (user, _, _) = story().await?;
    let mut story = Story::factory().create().await?;

    app.get(format!("/writing/stories/{}/release/edit", story.id))
        .acting_as(&user)
        .await
        .assert_forbidden();
    app.put(format!("/writing/stories/{}/release", story.id))
        .acting_as(&user)
        .json(json!({ "mode": "by_days", "public_wait": 7 }))
        .await
        .assert_forbidden();

    story.refresh().await?;

    assert_eq!(story.release_mode, ReleaseMode::Open);

    Ok(())
}

#[laravel::test]
async fn a_writer_sets_what_a_chapter_and_the_whole_story_cost(app: Application) -> laravel::Result<()> {
    let (user, _, mut story) = story().await?;
    let release = format!("/writing/stories/{}/release", story.id);

    app.put(&release)
        .acting_as(&user)
        .json(json!({ "mode": "by_days", "public_wait": 7, "chapter_price": "1,50", "story_price": "25" }))
        .await
        .assert_redirect_to(format!("/writing/stories/{}", story.id));

    story.refresh().await?;

    assert_eq!(story.chapter_price, Some(150));
    assert_eq!(story.story_price, Some(2500));

    app.get(format!("{release}/edit"))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("story.chapter_price", 150)
        .equals("story.story_price", 2500)
        .equals("currency", "usd");

    // A price that is left empty takes that off the shelf.
    app.put(&release)
        .acting_as(&user)
        .json(json!({ "mode": "by_days", "public_wait": 7, "chapter_price": "", "story_price": "25" }))
        .await
        .assert_redirect();

    story.refresh().await?;

    assert_eq!(story.chapter_price, None);
    assert_eq!(story.story_price, Some(2500));

    Ok(())
}

#[laravel::test]
async fn a_price_that_is_not_an_amount_the_site_takes_is_refused(app: Application) -> laravel::Result<()> {
    let (user, _, mut story) = story().await?;
    let release = format!("/writing/stories/{}/release", story.id);

    app.put(&release)
        .acting_as(&user)
        .from(&format!("{release}/edit"))
        .json(json!({ "mode": "by_days", "public_wait": 7, "chapter_price": "0.50", "story_price": "25" }))
        .await
        .assert_invalid(&["chapter_price"]);
    app.put(&release)
        .acting_as(&user)
        .from(&format!("{release}/edit"))
        .json(json!({ "mode": "by_days", "public_wait": 7, "chapter_price": "2", "story_price": "a lot" }))
        .await
        .assert_invalid(&["story_price"]);

    story.refresh().await?;

    assert_eq!(story.release_mode, ReleaseMode::Open);
    assert_eq!(story.chapter_price, None);
    assert_eq!(story.story_price, None);

    Ok(())
}

#[laravel::test]
async fn opening_a_story_to_everyone_keeps_the_prices_for_later(app: Application) -> laravel::Result<()> {
    let (user, writer, _) = story().await?;
    let mut story = create!(Story::factory() {
        writer: &writer,
        release_mode: ReleaseMode::ByDays,
        chapter_price: Some(150u32),
        story_price: Some(2500u32),
    })
    .await?;

    app.put(format!("/writing/stories/{}/release", story.id))
        .acting_as(&user)
        .json(json!({ "mode": "open" }))
        .await
        .assert_redirect();

    story.refresh().await?;

    assert_eq!(story.chapter_price, Some(150));
    assert_eq!(story.story_price, Some(2500));

    Ok(())
}
