use app::models::{Role, User, Writer};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use spatie_permission::HasRoles;

fn with_a_database_queue() -> Application {
    app::testing::configure()
        .with_env("QUEUE_CONNECTION", "database")
        .create()
}

async fn writer() -> laravel::Result<(User, Writer)> {
    let user = User::factory().create().await?;
    user.assign_role(Role::Writer).await?;

    let writer = create!(Writer::factory() {
        user: &user,
        pen_name: "Ada Quill",
    })
    .await?;

    Ok((user, writer))
}

#[laravel::test]
async fn a_writer_can_upload_an_avatar(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let (user, writer) = writer().await?;

    assert_eq!(writer.avatar_url().await?, None);

    app.post("/writer-profile/avatar")
        .acting_as(&user)
        .attach("avatar", Attachment::fake_image("me.png", 800, 600))
        .await
        .assert_redirect_to("/writer-profile/edit")
        .assert_session_has("status", "Your avatar is saved.");

    let url = writer.avatar_url().await?.expect("the writer has an avatar");

    assert!(url.contains("/storage/"), "{url} is not on the public disk");
    assert!(url.ends_with(".jpg"), "{url} is not the square version");

    app.get("/writers/ada-quill")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("writer.avatar_url", url.as_str());
    app.get("/writer-profile/edit")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("writer.avatar_url", url.as_str());

    Ok(())
}

#[laravel::test]
async fn a_new_avatar_replaces_the_old_one(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let (user, writer) = writer().await?;

    for name in ["first.png", "second.png"] {
        app.post("/writer-profile/avatar")
            .acting_as(&user)
            .attach("avatar", Attachment::fake_image(name, 500, 500))
            .await
            .assert_redirect_to("/writer-profile/edit");
    }

    app.assert_database_count("media", 1).await;
    assert!(writer.avatar_url().await?.is_some());

    Ok(())
}

#[laravel::test]
async fn a_writer_can_remove_their_avatar(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let (user, writer) = writer().await?;

    app.post("/writer-profile/avatar")
        .acting_as(&user)
        .attach("avatar", Attachment::fake_image("me.png", 500, 500))
        .await
        .assert_redirect();

    app.delete("/writer-profile/avatar")
        .acting_as(&user)
        .await
        .assert_redirect_to("/writer-profile/edit")
        .assert_session_has("status", "Your avatar is removed.");

    app.assert_database_empty("media").await;
    assert_eq!(writer.avatar_url().await?, None);

    Ok(())
}

#[laravel::test(app = with_a_database_queue)]
async fn the_files_of_a_removed_avatar_are_cleaned_up_on_the_default_queue(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let (user, _) = writer().await?;

    app.post("/writer-profile/avatar")
        .acting_as(&user)
        .attach("avatar", Attachment::fake_image("me.png", 500, 500))
        .await
        .assert_redirect();

    app.delete("/writer-profile/avatar")
        .acting_as(&user)
        .await
        .assert_redirect();

    app.assert_database_count("jobs", 1).await;
    app.assert_database_has("jobs", json!({ "queue": "default" })).await;

    Ok(())
}

#[laravel::test]
async fn an_avatar_must_be_a_jpeg_or_png_image(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let (user, _) = writer().await?;

    app.post("/writer-profile/avatar")
        .acting_as(&user)
        .from("/writer-profile/edit")
        .attach("avatar", Attachment::from_data("not an image", "me.png"))
        .await
        .assert_invalid(&["avatar"]);
    app.post("/writer-profile/avatar")
        .acting_as(&user)
        .from("/writer-profile/edit")
        .await
        .assert_invalid(&["avatar"]);

    app.assert_database_empty("media").await;

    Ok(())
}

#[laravel::test]
async fn an_avatar_cannot_be_larger_than_four_megabytes(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let (user, _) = writer().await?;

    app.post("/writer-profile/avatar")
        .acting_as(&user)
        .from("/writer-profile/edit")
        .attach("avatar", Attachment::fake("me.png", 5_000))
        .await
        .assert_invalid(&["avatar"]);

    Ok(())
}

#[laravel::test]
async fn deleting_a_writer_removes_their_avatar(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let (user, writer) = writer().await?;

    app.post("/writer-profile/avatar")
        .acting_as(&user)
        .attach("avatar", Attachment::fake_image("me.png", 500, 500))
        .await
        .assert_redirect();

    writer.delete().await?;

    app.assert_database_empty("media").await;

    Ok(())
}

#[laravel::test]
async fn readers_cannot_change_an_avatar(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;

    app.post("/writer-profile/avatar")
        .acting_as(&reader)
        .attach("avatar", Attachment::fake_image("me.png", 500, 500))
        .await
        .assert_forbidden();
    app.delete("/writer-profile/avatar")
        .acting_as(&reader)
        .await
        .assert_forbidden();

    Ok(())
}
