use app::models::{Chapter, Role, Story, StoryStatus, User, Writer};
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
async fn a_writer_sees_their_stories_newest_first(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    create!(Story::factory() { writer: &writer, title: "The Lighthouse" }).await?;
    create!(Story::factory() { writer: &writer, title: "The Harbour" }).await?;

    app.get("/writing/stories")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/stories/Index")
        .has_count("stories", 2)
        .equals("stories.0.title", "The Harbour")
        .equals("stories.0.status", "ongoing")
        .equals("stories.1.title", "The Lighthouse");

    Ok(())
}

#[laravel::test]
async fn a_writer_does_not_see_stories_of_other_writers(app: Application) -> laravel::Result<()> {
    let (user, _) = writer().await?;
    Story::factory().create().await?;

    app.get("/writing/stories")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("stories", 0);

    Ok(())
}

#[laravel::test]
async fn a_writer_can_create_a_story(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;

    app.get("/writing/stories/create")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/stories/Create");

    app.post("/writing/stories")
        .acting_as(&user)
        .form([("title", "The Lighthouse"), ("synopsis", "A keeper finds a letter.")])
        .await
        .assert_redirect()
        .assert_session_has("status", "Your story is created.");

    let story = writer.stories().first_or_fail().await?;

    app.get(format!("/writing/stories/{}", story.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/stories/Show")
        .equals("story.title", "The Lighthouse")
        .equals("story.status", "ongoing")
        .has_count("chapters", 0);

    app.assert_database_has(
        "stories",
        json!({
            "writer_id": writer.id,
            "title": "The Lighthouse",
            "slug": "the-lighthouse",
            "synopsis": "A keeper finds a letter.",
            "status": "ongoing",
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn two_stories_with_the_same_title_get_their_own_slug(app: Application) -> laravel::Result<()> {
    let (user, _) = writer().await?;
    create!(Story::factory() { title: "The Lighthouse" }).await?;

    app.post("/writing/stories")
        .acting_as(&user)
        .form([("title", "The Lighthouse")])
        .await
        .assert_redirect();

    app.assert_database_has("stories", json!({ "slug": "the-lighthouse" }))
        .await;
    app.assert_database_has("stories", json!({ "slug": "the-lighthouse-1" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_story_needs_a_title(app: Application) -> laravel::Result<()> {
    let (user, _) = writer().await?;

    app.post("/writing/stories")
        .acting_as(&user)
        .from("/writing/stories/create")
        .form([("title", ""), ("synopsis", "A keeper finds a letter.")])
        .await
        .assert_invalid(&["title"]);

    app.assert_database_count("stories", 0).await;

    Ok(())
}

#[laravel::test]
async fn the_page_of_a_story_lists_its_chapters_in_order(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    let story = create!(Story::factory() { writer: &writer }).await?;
    create!(Chapter::factory() { story: &story, position: 2, title: "The answer" }).await?;
    create!(Chapter::factory() { story: &story, position: 1, title: "The letter" }).await?;
    Chapter::factory().create().await?;

    app.get(format!("/writing/stories/{}", story.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("chapters", 2)
        .equals("chapters.0.title", "The letter")
        .equals("chapters.1.title", "The answer");

    Ok(())
}

#[laravel::test]
async fn a_writer_sees_their_story_in_the_form(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    let story = create!(Story::factory() {
        writer: &writer,
        title: "The Lighthouse",
        synopsis: "A keeper finds a letter.",
    })
    .await?;

    app.get(format!("/writing/stories/{}/edit", story.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/stories/Edit")
        .equals("story.id", story.id)
        .equals("story.title", "The Lighthouse")
        .equals("story.synopsis", "A keeper finds a letter.")
        .equals("story.status", "ongoing");

    Ok(())
}

#[laravel::test]
async fn a_writer_can_change_their_story(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    let story = create!(Story::factory() { writer: &writer, title: "The Lighthouse" }).await?;

    app.put(format!("/writing/stories/{}", story.id))
        .acting_as(&user)
        .form([
            ("title", "The Last Lighthouse"),
            ("synopsis", "The keeper leaves."),
            ("status", "completed"),
        ])
        .await
        .assert_redirect_to(format!("/writing/stories/{}/edit", story.id))
        .assert_session_has("status", "Your story is saved.");

    app.assert_database_has(
        "stories",
        json!({
            "id": story.id,
            "title": "The Last Lighthouse",
            "slug": "the-lighthouse",
            "synopsis": "The keeper leaves.",
            "status": "completed",
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_story_cannot_get_an_unknown_status(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    let mut story = create!(Story::factory() { writer: &writer }).await?;

    app.put(format!("/writing/stories/{}", story.id))
        .acting_as(&user)
        .from(&format!("/writing/stories/{}/edit", story.id))
        .form([("title", "The Lighthouse"), ("status", "abandoned")])
        .await
        .assert_invalid(&["status"]);

    story.refresh().await?;

    assert_eq!(story.status, StoryStatus::Ongoing);

    Ok(())
}

#[laravel::test]
async fn a_writer_cannot_change_the_story_of_another_writer(app: Application) -> laravel::Result<()> {
    let (user, _) = writer().await?;
    let mut story = create!(Story::factory() { title: "The Lighthouse" }).await?;

    app.get(format!("/writing/stories/{}", story.id))
        .acting_as(&user)
        .await
        .assert_forbidden();
    app.get(format!("/writing/stories/{}/edit", story.id))
        .acting_as(&user)
        .await
        .assert_forbidden();
    app.put(format!("/writing/stories/{}", story.id))
        .acting_as(&user)
        .form([("title", "Stolen"), ("status", "completed")])
        .await
        .assert_forbidden();

    story.refresh().await?;

    assert_eq!(story.title, "The Lighthouse");

    Ok(())
}

#[laravel::test]
async fn a_writer_can_delete_their_story(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    let story = create!(Story::factory() { writer: &writer }).await?;

    app.delete(format!("/writing/stories/{}", story.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/writing/stories")
        .assert_session_has("status", "Your story is deleted.");

    app.assert_model_missing(&story).await;

    Ok(())
}

#[laravel::test]
async fn a_writer_cannot_delete_the_story_of_another_writer(app: Application) -> laravel::Result<()> {
    let (user, _) = writer().await?;
    let story = Story::factory().create().await?;

    app.delete(format!("/writing/stories/{}", story.id))
        .acting_as(&user)
        .await
        .assert_forbidden();

    app.assert_model_exists(&story).await;

    Ok(())
}

#[laravel::test]
async fn readers_cannot_open_the_stories_of_a_writer(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;

    app.get("/writing/stories").acting_as(&reader).await.assert_forbidden();
    app.get("/writing/stories/create")
        .acting_as(&reader)
        .await
        .assert_forbidden();
    app.post("/writing/stories")
        .acting_as(&reader)
        .form([("title", "The Lighthouse")])
        .await
        .assert_forbidden();

    app.assert_database_count("stories", 0).await;

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_the_login_page(app: Application) {
    app.get("/writing/stories").await.assert_redirect_to("/login");
}
