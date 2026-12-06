use app::models::{Role, Story, User, Writer};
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
        .assert_redirect_to("/writing/stories")
        .assert_session_has("status", "Your story is created.");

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
        .assert_redirect_to("/writing/stories");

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
