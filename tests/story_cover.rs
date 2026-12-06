use app::models::{Role, Story, User, Writer};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use spatie_permission::HasRoles;

async fn story() -> laravel::Result<(User, Story)> {
    let user = User::factory().create().await?;
    user.assign_role(Role::Writer).await?;

    let writer = create!(Writer::factory() { user: &user }).await?;
    let story = create!(Story::factory() { writer: &writer }).await?;

    Ok((user, story))
}

#[laravel::test]
async fn a_writer_can_upload_a_cover_for_their_story(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let (user, story) = story().await?;

    assert_eq!(story.cover_url().await?, None);

    app.post(format!("/writing/stories/{}/cover", story.id))
        .acting_as(&user)
        .attach("cover", Attachment::fake_image("front.png", 1000, 1000))
        .await
        .assert_redirect_to(format!("/writing/stories/{}/edit", story.id))
        .assert_session_has("status", "The cover is saved.");

    let url = story.cover_url().await?.expect("the story has a cover");

    assert!(url.contains("/storage/"), "{url} is not on the public disk");
    assert!(url.ends_with(".jpg"), "{url} is not the upright version");

    app.get(format!("/writing/stories/{}/edit", story.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("story.cover_url", url.as_str());
    app.get("/writing/stories")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("stories.0.cover_url", url.as_str());

    Ok(())
}

#[laravel::test]
async fn a_new_cover_replaces_the_old_one(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let (user, story) = story().await?;

    for name in ["first.png", "second.png"] {
        app.post(format!("/writing/stories/{}/cover", story.id))
            .acting_as(&user)
            .attach("cover", Attachment::fake_image(name, 600, 900))
            .await
            .assert_redirect();
    }

    app.assert_database_count("media", 1).await;
    assert!(story.cover_url().await?.is_some());

    Ok(())
}

#[laravel::test]
async fn a_writer_can_remove_the_cover_of_their_story(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let (user, story) = story().await?;

    app.post(format!("/writing/stories/{}/cover", story.id))
        .acting_as(&user)
        .attach("cover", Attachment::fake_image("front.png", 600, 900))
        .await
        .assert_redirect();

    app.delete(format!("/writing/stories/{}/cover", story.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/writing/stories/{}/edit", story.id))
        .assert_session_has("status", "The cover is removed.");

    app.assert_database_empty("media").await;
    assert_eq!(story.cover_url().await?, None);

    Ok(())
}

#[laravel::test]
async fn a_cover_must_be_a_jpeg_or_png_image(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let (user, story) = story().await?;
    let form = format!("/writing/stories/{}/edit", story.id);

    app.post(format!("/writing/stories/{}/cover", story.id))
        .acting_as(&user)
        .from(&form)
        .attach("cover", Attachment::from_data("not an image", "front.png"))
        .await
        .assert_invalid(&["cover"]);
    app.post(format!("/writing/stories/{}/cover", story.id))
        .acting_as(&user)
        .from(&form)
        .await
        .assert_invalid(&["cover"]);

    app.assert_database_empty("media").await;

    Ok(())
}

#[laravel::test]
async fn a_cover_cannot_be_larger_than_four_megabytes(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let (user, story) = story().await?;

    app.post(format!("/writing/stories/{}/cover", story.id))
        .acting_as(&user)
        .from(&format!("/writing/stories/{}/edit", story.id))
        .attach("cover", Attachment::fake("front.png", 5_000))
        .await
        .assert_invalid(&["cover"]);

    Ok(())
}

#[laravel::test]
async fn deleting_a_story_removes_its_cover(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let (user, story) = story().await?;

    app.post(format!("/writing/stories/{}/cover", story.id))
        .acting_as(&user)
        .attach("cover", Attachment::fake_image("front.png", 600, 900))
        .await
        .assert_redirect();

    app.delete(format!("/writing/stories/{}", story.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/writing/stories");

    app.assert_database_empty("media").await;

    Ok(())
}

#[laravel::test]
async fn deleting_a_writer_removes_the_covers_of_their_stories(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let (user, story) = story().await?;

    app.post(format!("/writing/stories/{}/cover", story.id))
        .acting_as(&user)
        .attach("cover", Attachment::fake_image("front.png", 600, 900))
        .await
        .assert_redirect();

    user.writer().first_or_fail().await?.delete().await?;

    app.assert_model_missing(&story).await;
    app.assert_database_empty("media").await;

    Ok(())
}

#[laravel::test]
async fn a_writer_cannot_change_the_cover_of_another_writers_story(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let (user, _) = story().await?;
    let other = Story::factory().create().await?;

    app.post(format!("/writing/stories/{}/cover", other.id))
        .acting_as(&user)
        .attach("cover", Attachment::fake_image("front.png", 600, 900))
        .await
        .assert_forbidden();

    app.assert_database_empty("media").await;

    Ok(())
}

#[laravel::test]
async fn a_writer_cannot_remove_the_cover_of_another_writers_story(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let (user, _) = story().await?;
    let (owner, other) = story().await?;

    app.post(format!("/writing/stories/{}/cover", other.id))
        .acting_as(&owner)
        .attach("cover", Attachment::fake_image("front.png", 600, 900))
        .await
        .assert_redirect();

    app.delete(format!("/writing/stories/{}/cover", other.id))
        .acting_as(&user)
        .await
        .assert_forbidden();

    app.assert_database_count("media", 1).await;

    Ok(())
}

#[laravel::test]
async fn readers_cannot_change_a_cover(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let story = Story::factory().create().await?;

    app.post(format!("/writing/stories/{}/cover", story.id))
        .acting_as(&reader)
        .attach("cover", Attachment::fake_image("front.png", 600, 900))
        .await
        .assert_forbidden();
    app.delete(format!("/writing/stories/{}/cover", story.id))
        .acting_as(&reader)
        .await
        .assert_forbidden();

    Ok(())
}
