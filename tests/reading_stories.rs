use app::models::{Chapter, Story, Writer};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn days_ago(days: i64) -> Option<Timestamp> {
    Some(laravel::now().minus(days.days()).timestamp())
}

fn in_days(days: i64) -> Option<Timestamp> {
    Some(laravel::now().plus(days.days()).timestamp())
}

async fn chapter(
    story: &Story,
    position: i32,
    title: &str,
    published_at: Option<Timestamp>,
) -> laravel::Result<Chapter> {
    create!(Chapter::factory() {
        story: story,
        position: position,
        title: title,
        published_at: published_at,
    })
    .await
}

#[laravel::test]
async fn anyone_can_open_a_story_and_sees_the_chapters_that_are_out(app: Application) -> laravel::Result<()> {
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let story = create!(Story::factory() {
        writer: &writer,
        title: "The Lighthouse",
        synopsis: "A keeper finds a letter.",
    })
    .await?;
    chapter(&story, 2, "The answer", days_ago(1)).await?;
    chapter(&story, 1, "The letter", days_ago(8)).await?;
    chapter(&story, 3, "The storm", in_days(3)).await?;
    chapter(&story, 4, "The wreck", None).await?;

    app.get("/stories/the-lighthouse")
        .await
        .assert_ok()
        .assert_inertia()
        .component("stories/Show")
        .equals("story.title", "The Lighthouse")
        .equals("story.synopsis", "A keeper finds a letter.")
        .equals("story.status", "ongoing")
        .equals("writer.pen_name", "Ada Quill")
        .equals("writer.slug", "ada-quill")
        .has_count("chapters", 2)
        .equals("chapters.0.title", "The letter")
        .equals("chapters.1.title", "The answer");

    Ok(())
}

#[laravel::test]
async fn a_story_without_a_chapter_that_is_out_is_not_found(app: Application) -> laravel::Result<()> {
    let story = create!(Story::factory() { title: "The Lighthouse" }).await?;

    app.get("/stories/the-lighthouse").await.assert_not_found();

    chapter(&story, 1, "The letter", None).await?;
    chapter(&story, 2, "The answer", in_days(3)).await?;

    app.get("/stories/the-lighthouse").await.assert_not_found();

    app.travel(4.days());

    app.get("/stories/the-lighthouse")
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("chapters", 1)
        .equals("chapters.0.title", "The answer");

    Ok(())
}

#[laravel::test]
async fn anyone_can_read_a_chapter_that_is_out(app: Application) -> laravel::Result<()> {
    let story = create!(Story::factory() { title: "The Lighthouse" }).await?;
    let letter = chapter(&story, 1, "The letter", days_ago(8)).await?;
    chapter(&story, 2, "The draft", None).await?;
    let mut answer = chapter(&story, 3, "The answer", days_ago(1)).await?;
    update!(answer {
        body: "<p>She wrote <strong>back</strong>.</p>"
    })
    .await?;

    app.get(format!("/stories/the-lighthouse/chapters/{}", answer.id))
        .await
        .assert_ok()
        .assert_inertia()
        .component("stories/chapters/Show")
        .equals("story.title", "The Lighthouse")
        .equals("story.slug", "the-lighthouse")
        .equals("chapter.number", 2)
        .equals("chapter.title", "The answer")
        .equals("chapter.body", "<p>She wrote <strong>back</strong>.</p>")
        .equals("previous.id", letter.id)
        .equals("previous.title", "The letter")
        .equals("next", json!(null));

    app.get(format!("/stories/the-lighthouse/chapters/{}", letter.id))
        .await
        .assert_inertia()
        .equals("chapter.number", 1)
        .equals("previous", json!(null))
        .equals("next.id", answer.id);

    Ok(())
}

#[laravel::test]
async fn a_chapter_that_is_not_out_is_not_found(app: Application) -> laravel::Result<()> {
    let story = create!(Story::factory() { title: "The Lighthouse" }).await?;
    chapter(&story, 1, "The letter", days_ago(8)).await?;
    let draft = chapter(&story, 2, "The answer", None).await?;
    let scheduled = chapter(&story, 3, "The storm", in_days(3)).await?;
    let elsewhere = create!(Chapter::factory() { published_at: days_ago(1) }).await?;

    for id in [draft.id, scheduled.id, elsewhere.id] {
        app.get(format!("/stories/the-lighthouse/chapters/{id}"))
            .await
            .assert_not_found();
    }

    Ok(())
}
