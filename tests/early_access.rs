use app::models::{AccessGrant, Chapter, ReleaseMode, Role, Story, Tier, User, Writer};
use laravel::model::create;
use laravel::testing::prelude::*;
use spatie_permission::HasRoles;

/// A story with five chapters, of which the newest came out today and each one before it a day earlier.
async fn story(writer: &Writer, mode: ReleaseMode, public_wait: u32) -> laravel::Result<(Story, Vec<Chapter>)> {
    let story = create!(Story::factory() {
        writer: writer,
        title: "The Lighthouse",
        release_mode: mode,
        public_wait: public_wait,
    })
    .await?;
    let mut chapters = Vec::new();

    for position in 1..=5 {
        chapters.push(
            create!(Chapter::factory() {
                story: &story,
                position: position,
                title: format!("Chapter {position}"),
                body: concat!(
                    "<p>The lamp went <em>out</em>.</p>",
                    "<p>Nobody came &amp; nobody called, and the keeper sat down to wait for the morning boat.</p>",
                ),
                published_at: Some(laravel::now().minus((5 - i64::from(position)).days()).timestamp()),
            })
            .await?,
        );
    }

    Ok((story, chapters))
}

async fn reader_with(tier: &Tier) -> laravel::Result<User> {
    let reader = User::factory().create().await?;
    create!(AccessGrant::factory() { user: &reader, tier: tier }).await?;

    Ok(reader)
}

#[laravel::test]
async fn the_newest_chapters_of_a_story_can_stay_closed(app: Application) -> laravel::Result<()> {
    let writer = Writer::factory().create().await?;
    let (_, chapters) = story(&writer, ReleaseMode::ByChapters, 2).await?;

    app.get("/stories/the-lighthouse")
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("chapters", 5)
        .equals("chapters.2.lock", json!(null))
        .equals("chapters.3.lock.chapters_to_go", 1)
        .equals("chapters.4.lock.chapters_to_go", 2);

    app.get(format!("/stories/the-lighthouse/chapters/{}", chapters[2].id))
        .await
        .assert_inertia()
        .component("stories/chapters/Show");

    app.get(format!("/stories/the-lighthouse/chapters/{}", chapters[4].id))
        .await
        .assert_ok()
        .assert_inertia()
        .component("stories/chapters/Locked")
        .equals("chapter.number", 5)
        .equals("chapter.title", "Chapter 5")
        .equals("chapter.preview", "The lamp went out.")
        .missing("chapter.body")
        .equals("lock.chapters_to_go", 2)
        .equals("open_to", json!(null))
        .equals("previous.id", chapters[3].id)
        .equals("next", json!(null));

    Ok(())
}

#[laravel::test]
async fn a_new_chapter_opens_the_oldest_closed_one(app: Application) -> laravel::Result<()> {
    let writer = Writer::factory().create().await?;
    let (story, chapters) = story(&writer, ReleaseMode::ByChapters, 2).await?;

    create!(Chapter::factory() {
        story: &story,
        position: 6,
        published_at: Some(laravel::now().timestamp()),
    })
    .await?;

    app.get(format!("/stories/the-lighthouse/chapters/{}", chapters[3].id))
        .await
        .assert_inertia()
        .component("stories/chapters/Show");
    app.get(format!("/stories/the-lighthouse/chapters/{}", chapters[4].id))
        .await
        .assert_inertia()
        .component("stories/chapters/Locked")
        .equals("lock.chapters_to_go", 1);

    Ok(())
}

#[laravel::test]
async fn chapters_can_open_some_days_after_they_came_out(app: Application) -> laravel::Result<()> {
    let writer = Writer::factory().create().await?;
    app.freeze_second();
    let (_, chapters) = story(&writer, ReleaseMode::ByDays, 3).await?;
    let in_two_days = laravel::now().plus(2.days()).timestamp();

    app.get("/stories/the-lighthouse")
        .await
        .assert_inertia()
        .equals("chapters.1.lock", json!(null))
        .equals(
            "chapters.2.lock.until",
            laravel::now().plus(1.day()).timestamp().to_string(),
        )
        .equals("chapters.3.lock.until", in_two_days.to_string());

    app.get(format!("/stories/the-lighthouse/chapters/{}", chapters[3].id))
        .await
        .assert_inertia()
        .component("stories/chapters/Locked")
        .equals("lock.until", in_two_days.to_string());

    app.travel(2.days());

    app.get(format!("/stories/the-lighthouse/chapters/{}", chapters[3].id))
        .await
        .assert_inertia()
        .component("stories/chapters/Show")
        .has("chapter.body");

    Ok(())
}

#[laravel::test]
async fn a_reader_with_a_tier_reads_sooner(app: Application) -> laravel::Result<()> {
    let writer = Writer::factory().create().await?;
    let (story, chapters) = story(&writer, ReleaseMode::ByChapters, 3).await?;
    let reader_tier = create!(Tier::factory() { writer: &writer, name: "Reader", level: 1 }).await?;
    let patron_tier = create!(Tier::factory() { writer: &writer, name: "Patron", level: 2 }).await?;
    story
        .set_tier_waits(&[(reader_tier.id, 1), (patron_tier.id, 0)])
        .await?;
    let reader = reader_with(&reader_tier).await?;
    let patron = reader_with(&patron_tier).await?;
    let nobody = User::factory().create().await?;

    app.get("/stories/the-lighthouse")
        .acting_as(&nobody)
        .await
        .assert_inertia()
        .equals("chapters.1.lock", json!(null))
        .equals("chapters.2.lock.chapters_to_go", 1);
    app.get("/stories/the-lighthouse")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("chapters.3.lock", json!(null))
        .equals("chapters.4.lock.chapters_to_go", 1);
    app.get("/stories/the-lighthouse")
        .acting_as(&patron)
        .await
        .assert_inertia()
        .equals("chapters.4.lock", json!(null));

    app.get(format!("/stories/the-lighthouse/chapters/{}", chapters[3].id))
        .acting_as(&nobody)
        .await
        .assert_inertia()
        .component("stories/chapters/Locked")
        .equals("open_to", "Reader");
    app.get(format!("/stories/the-lighthouse/chapters/{}", chapters[4].id))
        .acting_as(&reader)
        .await
        .assert_inertia()
        .component("stories/chapters/Locked")
        .equals("open_to", "Patron");
    app.get(format!("/stories/the-lighthouse/chapters/{}", chapters[4].id))
        .acting_as(&patron)
        .await
        .assert_inertia()
        .component("stories/chapters/Show");

    Ok(())
}

#[laravel::test]
async fn a_tier_without_a_wait_of_its_own_waits_as_long_as_the_tier_below(app: Application) -> laravel::Result<()> {
    let writer = Writer::factory().create().await?;
    let (story, _) = story(&writer, ReleaseMode::ByChapters, 3).await?;
    let reader_tier = create!(Tier::factory() { writer: &writer, level: 1 }).await?;
    let patron_tier = create!(Tier::factory() { writer: &writer, level: 2 }).await?;
    story.set_tier_waits(&[(reader_tier.id, 1)]).await?;
    let patron = reader_with(&patron_tier).await?;

    app.get("/stories/the-lighthouse")
        .acting_as(&patron)
        .await
        .assert_inertia()
        .equals("chapters.3.lock", json!(null))
        .equals("chapters.4.lock.chapters_to_go", 1);

    Ok(())
}

#[laravel::test]
async fn a_tier_that_has_ended_or_is_from_another_writer_does_not_count(app: Application) -> laravel::Result<()> {
    let writer = Writer::factory().create().await?;
    let (story, _) = story(&writer, ReleaseMode::ByChapters, 1).await?;
    let patron_tier = create!(Tier::factory() { writer: &writer }).await?;
    story.set_tier_waits(&[(patron_tier.id, 0)]).await?;
    let former = User::factory().create().await?;
    create!(AccessGrant::factory() {
        user: &former,
        tier: &patron_tier,
        ends_at: Some(laravel::now().minus(1.hour()).timestamp()),
    })
    .await?;
    let elsewhere = reader_with(&Tier::factory().create().await?).await?;

    for reader in [&former, &elsewhere] {
        app.get("/stories/the-lighthouse")
            .acting_as(reader)
            .await
            .assert_inertia()
            .equals("chapters.4.lock.chapters_to_go", 1);
    }

    Ok(())
}

#[laravel::test]
async fn the_writer_and_an_admin_read_everything_that_is_out(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let writer = create!(Writer::factory() { user: &owner }).await?;
    let (_, chapters) = story(&writer, ReleaseMode::ByDays, 30).await?;
    let admin = User::factory().create().await?;
    admin.assign_role(Role::Admin).await?;

    for user in [&owner, &admin] {
        app.get(format!("/stories/the-lighthouse/chapters/{}", chapters[4].id))
            .acting_as(user)
            .await
            .assert_inertia()
            .component("stories/chapters/Show");
    }

    Ok(())
}

#[laravel::test]
async fn an_open_story_has_no_closed_chapters(app: Application) -> laravel::Result<()> {
    let writer = Writer::factory().create().await?;
    let (_, chapters) = story(&writer, ReleaseMode::Open, 4).await?;

    app.get("/stories/the-lighthouse")
        .await
        .assert_inertia()
        .equals("chapters.4.lock", json!(null));
    app.get(format!("/stories/the-lighthouse/chapters/{}", chapters[4].id))
        .await
        .assert_inertia()
        .component("stories/chapters/Show");

    Ok(())
}
