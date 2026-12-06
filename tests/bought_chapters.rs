use app::models::{AccessGrant, Chapter, Purchase, ReleaseMode, Role, Story, Tier, User, Writer};
use laravel::model::create;
use laravel::testing::prelude::*;
use spatie_permission::HasRoles;

/// A story of which the three newest chapters are closed to readers without a tier.
/// Its five chapters came out a day after each other, the newest today.
async fn story(writer: &Writer) -> laravel::Result<(Story, Vec<Chapter>)> {
    let story = create!(Story::factory() {
        writer: writer,
        title: "The Lighthouse",
        release_mode: ReleaseMode::ByChapters,
        public_wait: 3u32,
    })
    .await?;
    let mut chapters = Vec::new();

    for position in 1..=5 {
        chapters.push(chapter(&story, position, 5 - i64::from(position)).await?);
    }

    Ok((story, chapters))
}

async fn chapter(story: &Story, position: i32, days_ago: i64) -> laravel::Result<Chapter> {
    create!(Chapter::factory() {
        story: story,
        position: position,
        title: format!("Chapter {position}"),
        published_at: Some(laravel::now().minus(days_ago.days()).timestamp()),
    })
    .await
}

async fn writer() -> laravel::Result<(User, Writer)> {
    let user = User::factory().create().await?;
    user.assign_role(Role::Writer).await?;

    let writer = create!(Writer::factory() { user: &user }).await?;

    Ok((user, writer))
}

fn page_of(chapter: &Chapter) -> String {
    format!("/stories/the-lighthouse/chapters/{}", chapter.id)
}

#[laravel::test]
async fn a_chapter_that_a_reader_bought_is_open_to_them(app: Application) -> laravel::Result<()> {
    let (_, writer) = writer().await?;
    let (story, chapters) = story(&writer).await?;
    let reader = User::factory().create().await?;
    let someone_else = User::factory().create().await?;
    create!(Purchase::factory() { user: &reader, story: &story, chapter_id: Some(chapters[3].id) }).await?;

    app.get(page_of(&chapters[3]))
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .component("stories/chapters/Show")
        .equals("chapter.title", "Chapter 4");
    app.get(page_of(&chapters[4]))
        .acting_as(&reader)
        .await
        .assert_inertia()
        .component("stories/chapters/Locked");
    app.get(page_of(&chapters[3]))
        .acting_as(&someone_else)
        .await
        .assert_inertia()
        .component("stories/chapters/Locked");

    app.get("/stories/the-lighthouse")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("chapters.2.lock.chapters_to_go", 1)
        .equals("chapters.3.lock", json!(null))
        .equals("chapters.4.lock.chapters_to_go", 3);

    Ok(())
}

#[laravel::test]
async fn a_story_that_a_reader_bought_is_open_with_the_chapters_that_come_later(
    app: Application,
) -> laravel::Result<()> {
    let (_, writer) = writer().await?;
    let (story, chapters) = story(&writer).await?;
    let another_story = Story::factory().create().await?;
    let reader = User::factory().create().await?;
    let who_bought_another = User::factory().create().await?;
    create!(Purchase::factory() { user: &reader, story: &story }).await?;
    create!(Purchase::factory() { user: &who_bought_another, story: &another_story }).await?;

    let later = chapter(&story, 6, 0).await?;

    for chapter in [&chapters[2], &chapters[4], &later] {
        app.get(page_of(chapter))
            .acting_as(&reader)
            .await
            .assert_inertia()
            .component("stories/chapters/Show");
    }

    app.get("/stories/the-lighthouse")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .has_count("chapters", 6)
        .equals("chapters.5.lock", json!(null));
    app.get(page_of(&later))
        .acting_as(&who_bought_another)
        .await
        .assert_inertia()
        .component("stories/chapters/Locked");

    Ok(())
}

#[laravel::test]
async fn a_chapter_that_is_kept_for_a_tier_stays_with_that_tier(app: Application) -> laravel::Result<()> {
    let (_, writer) = writer().await?;
    let (story, _) = story(&writer).await?;
    let patron = create!(Tier::factory() { writer: &writer, name: "Patron", level: 1 }).await?;
    let extra = create!(Chapter::factory() {
        story: &story,
        position: 6,
        title: "An extra",
        published_at: Some(laravel::now().timestamp()),
        minimum_tier: &patron,
    })
    .await?;
    let who_bought_the_story = User::factory().create().await?;
    create!(Purchase::factory() { user: &who_bought_the_story, story: &story }).await?;
    let who_bought_and_has_the_tier = User::factory().create().await?;
    create!(Purchase::factory() { user: &who_bought_and_has_the_tier, story: &story }).await?;
    create!(AccessGrant::factory() { user: &who_bought_and_has_the_tier, tier: &patron }).await?;

    app.get(page_of(&extra))
        .acting_as(&who_bought_the_story)
        .await
        .assert_inertia()
        .component("stories/chapters/Locked")
        .equals("lock.tier", "Patron");
    app.get(page_of(&extra))
        .acting_as(&who_bought_and_has_the_tier)
        .await
        .assert_inertia()
        .component("stories/chapters/Show");

    Ok(())
}

#[laravel::test]
async fn a_writer_cannot_delete_what_readers_bought(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    let (story, chapters) = story(&writer).await?;
    create!(Purchase::factory() { story: &story, chapter_id: Some(chapters[4].id) }).await?;

    let bought = format!("/writing/stories/{}/chapters/{}", story.id, chapters[4].id);
    let not_bought = format!("/writing/stories/{}/chapters/{}", story.id, chapters[3].id);

    app.get(format!("{bought}/edit"))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("bought", true);
    app.get(format!("{not_bought}/edit"))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("bought", false);
    app.get(format!("/writing/stories/{}/edit", story.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("bought", true);

    app.delete(&bought).acting_as(&user).await.assert_invalid(&["chapter"]);
    app.delete(format!("/writing/stories/{}", story.id))
        .acting_as(&user)
        .await
        .assert_invalid(&["story"]);
    app.delete(&not_bought).acting_as(&user).await.assert_redirect();

    app.assert_database_has("chapters", json!({ "id": chapters[4].id }))
        .await;
    app.assert_database_missing("chapters", json!({ "id": chapters[3].id }))
        .await;
    app.assert_database_has("stories", json!({ "id": story.id })).await;

    Ok(())
}

#[laravel::test]
async fn a_story_nobody_bought_can_still_be_deleted(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    let (story, _) = story(&writer).await?;
    create!(Purchase::factory() { story: &Story::factory().create().await? }).await?;

    app.get(format!("/writing/stories/{}/edit", story.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("bought", false);
    app.delete(format!("/writing/stories/{}", story.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/writing/stories");

    app.assert_database_missing("stories", json!({ "id": story.id })).await;

    Ok(())
}
