use app::models::{Chapter, Role, Story, User, Writer};
use laravel::model::create;
use laravel::testing::prelude::*;
use spatie_permission::HasRoles;

async fn story() -> laravel::Result<(User, Story)> {
    let user = User::factory().create().await?;
    user.assign_role(Role::Writer).await?;

    let writer = create!(Writer::factory() { user: &user }).await?;
    let story = create!(Story::factory() { writer: &writer, title: "The Lighthouse" }).await?;

    Ok((user, story))
}

#[laravel::test]
async fn a_writer_can_add_a_chapter_to_their_story(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;

    app.get(format!("/writing/stories/{}/chapters/create", story.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/chapters/Create")
        .equals("story.id", story.id)
        .equals("story.title", "The Lighthouse");

    app.post(format!("/writing/stories/{}/chapters", story.id))
        .acting_as(&user)
        .form([
            ("title", "The letter"),
            ("body", "<p>It came on a <em>Tuesday</em>.</p>"),
        ])
        .await
        .assert_redirect_to(format!("/writing/stories/{}", story.id))
        .assert_session_has("status", "The chapter is added.");

    app.assert_database_has(
        "chapters",
        json!({
            "story_id": story.id,
            "position": 1,
            "title": "The letter",
            "body": "<p>It came on a <em>Tuesday</em>.</p>",
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_new_chapter_comes_after_the_last_one(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    create!(Chapter::factory() { story: &story, position: 4 }).await?;
    create!(Chapter::factory() { position: 9 }).await?;

    app.post(format!("/writing/stories/{}/chapters", story.id))
        .acting_as(&user)
        .form([("title", "The answer")])
        .await
        .assert_redirect();

    app.assert_database_has("chapters", json!({ "title": "The answer", "position": 5, "body": "" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn the_text_of_a_chapter_is_cleaned(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;

    app.post(format!("/writing/stories/{}/chapters", story.id))
        .acting_as(&user)
        .form([
            ("title", "The letter"),
            (
                "body",
                r#"<p onclick="alert(1)">Dear keeper,</p><script>alert(2)</script><img src="x" onerror="alert(3)">"#,
            ),
        ])
        .await
        .assert_redirect();

    app.assert_database_has("chapters", json!({ "body": "<p>Dear keeper,</p>" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_writer_sees_their_chapter_in_the_form(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let chapter = create!(Chapter::factory() {
        story: &story,
        title: "The letter",
        body: "<p>It came on a Tuesday.</p>",
    })
    .await?;

    app.get(format!("/writing/stories/{}/chapters/{}/edit", story.id, chapter.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/chapters/Edit")
        .equals("story.title", "The Lighthouse")
        .equals("chapter.id", chapter.id)
        .equals("chapter.title", "The letter")
        .equals("chapter.body", "<p>It came on a Tuesday.</p>");

    Ok(())
}

#[laravel::test]
async fn a_writer_can_change_their_chapter(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let chapter = create!(Chapter::factory() { story: &story, position: 3 }).await?;

    app.put(format!("/writing/stories/{}/chapters/{}", story.id, chapter.id))
        .acting_as(&user)
        .form([
            ("title", "The answer"),
            ("body", r#"<p style="color: red">She wrote <strong>back</strong>.</p>"#),
        ])
        .await
        .assert_redirect_to(format!("/writing/stories/{}/chapters/{}/edit", story.id, chapter.id))
        .assert_session_has("status", "The chapter is saved.");

    app.assert_database_has(
        "chapters",
        json!({
            "id": chapter.id,
            "position": 3,
            "title": "The answer",
            "body": "<p>She wrote <strong>back</strong>.</p>",
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_chapter_is_only_found_under_its_own_story(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let mut elsewhere = create!(Chapter::factory() { title: "Not yours" }).await?;

    app.get(format!("/writing/stories/{}/chapters/{}/edit", story.id, elsewhere.id))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.put(format!("/writing/stories/{}/chapters/{}", story.id, elsewhere.id))
        .acting_as(&user)
        .form([("title", "Stolen")])
        .await
        .assert_not_found();

    elsewhere.refresh().await?;

    assert_eq!(elsewhere.title, "Not yours");

    Ok(())
}

#[laravel::test]
async fn a_writer_cannot_change_a_chapter_of_another_writer(app: Application) -> laravel::Result<()> {
    let (user, _) = story().await?;
    let mut chapter = create!(Chapter::factory() { title: "Not yours" }).await?;

    app.get(format!(
        "/writing/stories/{}/chapters/{}/edit",
        chapter.story_id, chapter.id
    ))
    .acting_as(&user)
    .await
    .assert_forbidden();
    app.put(format!("/writing/stories/{}/chapters/{}", chapter.story_id, chapter.id))
        .acting_as(&user)
        .form([("title", "Stolen")])
        .await
        .assert_forbidden();

    chapter.refresh().await?;

    assert_eq!(chapter.title, "Not yours");

    Ok(())
}

#[laravel::test]
async fn a_writer_can_delete_their_chapter(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let chapter = create!(Chapter::factory() { story: &story, position: 1 }).await?;
    let kept = create!(Chapter::factory() { story: &story, position: 2 }).await?;

    app.delete(format!("/writing/stories/{}/chapters/{}", story.id, chapter.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/writing/stories/{}", story.id))
        .assert_session_has("status", "The chapter is deleted.");

    app.assert_model_missing(&chapter).await;
    app.assert_model_exists(&kept).await;

    Ok(())
}

#[laravel::test]
async fn a_writer_cannot_delete_a_chapter_of_another_writer(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let chapter = Chapter::factory().create().await?;

    app.delete(format!("/writing/stories/{}/chapters/{}", chapter.story_id, chapter.id))
        .acting_as(&user)
        .await
        .assert_forbidden();
    app.delete(format!("/writing/stories/{}/chapters/{}", story.id, chapter.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    app.assert_model_exists(&chapter).await;

    Ok(())
}

#[laravel::test]
async fn a_chapter_needs_a_title(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;

    app.post(format!("/writing/stories/{}/chapters", story.id))
        .acting_as(&user)
        .from(&format!("/writing/stories/{}/chapters/create", story.id))
        .form([("title", ""), ("body", "<p>Text</p>")])
        .await
        .assert_invalid(&["title"]);

    app.assert_database_empty("chapters").await;

    Ok(())
}

#[laravel::test]
async fn a_writer_cannot_add_a_chapter_to_the_story_of_another_writer(app: Application) -> laravel::Result<()> {
    let (user, _) = story().await?;
    let other = Story::factory().create().await?;

    app.get(format!("/writing/stories/{}/chapters/create", other.id))
        .acting_as(&user)
        .await
        .assert_forbidden();
    app.post(format!("/writing/stories/{}/chapters", other.id))
        .acting_as(&user)
        .form([("title", "The letter")])
        .await
        .assert_forbidden();

    app.assert_database_empty("chapters").await;

    Ok(())
}

#[laravel::test]
async fn readers_cannot_add_chapters(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let story = Story::factory().create().await?;

    app.get(format!("/writing/stories/{}/chapters/create", story.id))
        .acting_as(&reader)
        .await
        .assert_forbidden();
    app.post(format!("/writing/stories/{}/chapters", story.id))
        .acting_as(&reader)
        .form([("title", "The letter")])
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_new_chapter_is_a_draft(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;

    app.post(format!("/writing/stories/{}/chapters", story.id))
        .acting_as(&user)
        .form([("title", "The letter")])
        .await
        .assert_redirect();

    app.assert_database_has("chapters", json!({ "title": "The letter", "published_at": null }))
        .await;

    app.get(format!("/writing/stories/{}", story.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("chapters.0.state", "draft")
        .equals("chapters.0.published_at", json!(null));

    Ok(())
}

#[laravel::test]
async fn a_writer_can_publish_a_chapter_right_away(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    app.freeze_second();

    app.post(format!("/writing/stories/{}/chapters", story.id))
        .acting_as(&user)
        .form([("title", "The letter"), ("state", "published"), ("publish_at", "")])
        .await
        .assert_redirect();

    let chapter = story.chapters().first_or_fail().await?;

    assert_eq!(chapter.published_at, Some(laravel::now().timestamp()));

    app.get(format!("/writing/stories/{}/chapters/{}/edit", story.id, chapter.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("chapter.state", "published");

    Ok(())
}

#[laravel::test]
async fn a_writer_can_schedule_a_chapter(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    app.freeze_second();
    let friday = laravel::now().plus(3.days()).timestamp();

    app.post(format!("/writing/stories/{}/chapters", story.id))
        .acting_as(&user)
        .form([
            ("title", "The letter"),
            ("state", "scheduled"),
            ("publish_at", &friday.to_string()),
        ])
        .await
        .assert_redirect();

    let chapter = story.chapters().first_or_fail().await?;

    assert_eq!(chapter.published_at, Some(friday));

    app.get(format!("/writing/stories/{}", story.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("chapters.0.state", "scheduled")
        .equals("chapters.0.published_at", friday.to_string());

    app.travel(4.days());

    app.get(format!("/writing/stories/{}", story.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("chapters.0.state", "published");

    Ok(())
}

#[laravel::test]
async fn a_scheduled_chapter_needs_a_time_that_is_still_to_come(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let yesterday = laravel::now().minus(1.day()).timestamp().to_string();

    for time in ["", &yesterday, "next friday"] {
        app.post(format!("/writing/stories/{}/chapters", story.id))
            .acting_as(&user)
            .from(&format!("/writing/stories/{}/chapters/create", story.id))
            .form([("title", "The letter"), ("state", "scheduled"), ("publish_at", time)])
            .await
            .assert_invalid(&["publish_at"]);
    }

    app.assert_database_empty("chapters").await;

    Ok(())
}

#[laravel::test]
async fn a_chapter_cannot_get_an_unknown_state(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;

    app.post(format!("/writing/stories/{}/chapters", story.id))
        .acting_as(&user)
        .from(&format!("/writing/stories/{}/chapters/create", story.id))
        .form([("title", "The letter"), ("state", "leaked")])
        .await
        .assert_invalid(&["state"]);

    app.assert_database_empty("chapters").await;

    Ok(())
}

#[laravel::test]
async fn a_published_chapter_keeps_the_moment_it_came_out(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    app.freeze_second();
    let last_week = laravel::now().minus(7.days()).timestamp();
    let mut chapter = create!(Chapter::factory() { story: &story, published_at: Some(last_week) }).await?;

    app.put(format!("/writing/stories/{}/chapters/{}", story.id, chapter.id))
        .acting_as(&user)
        .form([("title", "The letter, again"), ("state", "published")])
        .await
        .assert_redirect();

    chapter.refresh().await?;

    assert_eq!(chapter.title, "The letter, again");
    assert_eq!(chapter.published_at, Some(last_week));

    Ok(())
}

#[laravel::test]
async fn a_scheduled_chapter_can_be_published_right_away(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    app.freeze_second();
    let friday = laravel::now().plus(3.days()).timestamp();
    let mut chapter = create!(Chapter::factory() { story: &story, published_at: Some(friday) }).await?;

    app.put(format!("/writing/stories/{}/chapters/{}", story.id, chapter.id))
        .acting_as(&user)
        .form([("title", "The letter"), ("state", "published")])
        .await
        .assert_redirect();

    chapter.refresh().await?;

    assert_eq!(chapter.published_at, Some(laravel::now().timestamp()));

    Ok(())
}

#[laravel::test]
async fn a_writer_can_take_a_chapter_back_to_a_draft(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let last_week = laravel::now().minus(7.days()).timestamp();
    let mut chapter = create!(Chapter::factory() { story: &story, published_at: Some(last_week) }).await?;

    app.put(format!("/writing/stories/{}/chapters/{}", story.id, chapter.id))
        .acting_as(&user)
        .form([("title", "The letter"), ("state", "draft")])
        .await
        .assert_redirect();

    chapter.refresh().await?;

    assert_eq!(chapter.published_at, None);

    Ok(())
}
