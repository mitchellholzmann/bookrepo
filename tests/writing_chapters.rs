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
