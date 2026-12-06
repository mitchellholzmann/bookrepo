use app::models::{AccessGrant, Chapter, ReleaseMode, Role, Story, Tier, User, Writer};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use spatie_permission::HasRoles;

/// A writer with the tiers Reader and Patron, and a story of five chapters that are out.
async fn story(mode: ReleaseMode, public_wait: u32) -> laravel::Result<(User, Story, Vec<Chapter>, [Tier; 2])> {
    let user = User::factory().create().await?;
    user.assign_role(Role::Writer).await?;

    let writer = create!(Writer::factory() { user: &user }).await?;
    let story = create!(Story::factory() {
        writer: &writer,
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
                published_at: Some(laravel::now().minus((6 - i64::from(position)).days()).timestamp()),
            })
            .await?,
        );
    }

    let reader = create!(Tier::factory() { writer: &writer, name: "Reader", level: 1 }).await?;
    let patron = create!(Tier::factory() { writer: &writer, name: "Patron", level: 2 }).await?;

    Ok((user, story, chapters, [reader, patron]))
}

async fn reader_with(tier: &Tier) -> laravel::Result<User> {
    let reader = User::factory().create().await?;
    create!(AccessGrant::factory() { user: &reader, tier: tier }).await?;

    Ok(reader)
}

#[laravel::test]
async fn a_chapter_can_be_open_to_everyone_whatever_the_story_says(app: Application) -> laravel::Result<()> {
    let (_, _, mut chapters, _) = story(ReleaseMode::ByDays, 30).await?;
    update!(chapters[0] { always_open: true }).await?;

    app.get("/stories/the-lighthouse")
        .await
        .assert_inertia()
        .equals("chapters.0.lock", json!(null))
        .has("chapters.1.lock.until");
    app.get(format!("/stories/the-lighthouse/chapters/{}", chapters[0].id))
        .await
        .assert_inertia()
        .component("stories/chapters/Show");

    Ok(())
}

#[laravel::test]
async fn a_chapter_can_be_kept_for_a_tier_and_the_tiers_above_it(app: Application) -> laravel::Result<()> {
    let (owner, _, mut chapters, [reader_tier, patron_tier]) = story(ReleaseMode::Open, 0).await?;
    update!(chapters[2] { minimum_tier_id: Some(reader_tier.id) }).await?;
    update!(chapters[4] { minimum_tier_id: Some(patron_tier.id) }).await?;
    let reader = reader_with(&reader_tier).await?;
    let patron = reader_with(&patron_tier).await?;

    app.get("/stories/the-lighthouse")
        .await
        .assert_inertia()
        .equals("chapters.1.lock", json!(null))
        .equals("chapters.2.lock.tier", "Reader")
        .equals("chapters.4.lock.tier", "Patron");
    app.get("/stories/the-lighthouse")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("chapters.2.lock", json!(null))
        .equals("chapters.4.lock.tier", "Patron");
    app.get("/stories/the-lighthouse")
        .acting_as(&patron)
        .await
        .assert_inertia()
        .equals("chapters.2.lock", json!(null))
        .equals("chapters.4.lock", json!(null));

    app.get(format!("/stories/the-lighthouse/chapters/{}", chapters[4].id))
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .component("stories/chapters/Locked")
        .equals("lock.tier", "Patron")
        .missing("chapter.body");

    for user in [&patron, &owner] {
        app.get(format!("/stories/the-lighthouse/chapters/{}", chapters[4].id))
            .acting_as(user)
            .await
            .assert_inertia()
            .component("stories/chapters/Show");
    }

    Ok(())
}

#[laravel::test]
async fn chapters_with_readers_of_their_own_do_not_count_as_newest_chapters(app: Application) -> laravel::Result<()> {
    let (_, _, mut chapters, [_, patron_tier]) = story(ReleaseMode::ByChapters, 1).await?;
    update!(chapters[4] { minimum_tier_id: Some(patron_tier.id) }).await?;
    update!(chapters[3] { always_open: true }).await?;

    app.get("/stories/the-lighthouse")
        .await
        .assert_inertia()
        .equals("chapters.1.lock", json!(null))
        .equals("chapters.2.lock.chapters_to_go", 1)
        .equals("chapters.3.lock", json!(null))
        .equals("chapters.4.lock.tier", "Patron");

    Ok(())
}

#[laravel::test]
async fn a_writer_chooses_who_can_read_a_chapter(app: Application) -> laravel::Result<()> {
    let (user, story, mut chapters, [reader_tier, patron_tier]) = story(ReleaseMode::Open, 0).await?;
    let chapter = &mut chapters[0];
    let address = format!("/writing/stories/{}/chapters/{}", story.id, chapter.id);

    app.put(&address)
        .acting_as(&user)
        .form([
            ("title", "Chapter 1"),
            ("state", "published"),
            ("access", "tier"),
            ("minimum_tier_id", &patron_tier.id.to_string()),
        ])
        .await
        .assert_redirect();

    chapter.refresh().await?;
    assert_eq!(chapter.minimum_tier_id, Some(patron_tier.id));
    assert!(!chapter.always_open);

    app.get(format!("{address}/edit"))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("chapter.access", "tier")
        .equals("chapter.minimum_tier_id", patron_tier.id)
        .has_count("tiers", 2)
        .equals("tiers.0.id", reader_tier.id)
        .equals("tiers.1.name", "Patron");
    app.get(format!("/writing/stories/{}", story.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("chapters.0.access", "tier")
        .equals("chapters.0.minimum_tier", "Patron")
        .equals("chapters.1.access", "story");

    app.put(&address)
        .acting_as(&user)
        .form([
            ("title", "Chapter 1"),
            ("state", "published"),
            ("access", "open"),
            ("minimum_tier_id", ""),
        ])
        .await
        .assert_redirect();

    chapter.refresh().await?;
    assert_eq!(chapter.minimum_tier_id, None);
    assert!(chapter.always_open);

    app.put(&address)
        .acting_as(&user)
        .form([("title", "Chapter 1"), ("state", "published")])
        .await
        .assert_redirect();

    chapter.refresh().await?;
    assert_eq!(chapter.minimum_tier_id, None);
    assert!(!chapter.always_open);

    Ok(())
}

#[laravel::test]
async fn a_new_chapter_can_be_kept_for_a_tier_of_the_writer_only(app: Application) -> laravel::Result<()> {
    let (user, story, _, [_, patron_tier]) = story(ReleaseMode::Open, 0).await?;
    let of_another_writer = Tier::factory().create().await?;
    let address = format!("/writing/stories/{}/chapters", story.id);

    for tier in ["", &of_another_writer.id.to_string()] {
        app.post(&address)
            .acting_as(&user)
            .from(&format!("{address}/create"))
            .form([("title", "The bonus"), ("access", "tier"), ("minimum_tier_id", tier)])
            .await
            .assert_invalid(&["minimum_tier_id"]);
    }

    app.post(&address)
        .acting_as(&user)
        .form([
            ("title", "The bonus"),
            ("access", "tier"),
            ("minimum_tier_id", &patron_tier.id.to_string()),
        ])
        .await
        .assert_redirect();

    app.assert_database_has(
        "chapters",
        json!({ "title": "The bonus", "minimum_tier_id": patron_tier.id, "always_open": false }),
    )
    .await;
    app.assert_database_count("chapters", 6).await;

    Ok(())
}

#[laravel::test]
async fn a_tier_cannot_be_deleted_while_chapters_are_kept_for_it(app: Application) -> laravel::Result<()> {
    let (user, _, mut chapters, [reader_tier, patron_tier]) = story(ReleaseMode::Open, 0).await?;
    update!(chapters[4] { minimum_tier_id: Some(patron_tier.id) }).await?;

    app.get(format!("/writing/tiers/{}/edit", patron_tier.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("in_use", true);
    app.delete(format!("/writing/tiers/{}", patron_tier.id))
        .acting_as(&user)
        .from(&format!("/writing/tiers/{}/edit", patron_tier.id))
        .await
        .assert_invalid(&["tier"]);

    app.assert_model_exists(&patron_tier).await;

    app.get(format!("/writing/tiers/{}/edit", reader_tier.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("in_use", false);

    Ok(())
}
