use app::models::{Role, User, Writer};
use laravel::model::create;
use laravel::testing::prelude::*;
use spatie_permission::HasRoles;

async fn writer() -> laravel::Result<(User, Writer)> {
    let user = User::factory().create().await?;
    user.assign_role(Role::Writer).await?;

    let writer = create!(Writer::factory() {
        user: &user,
        pen_name: "Ada Quill",
        bio: "Writes about lighthouses and the sea.",
    })
    .await?;

    Ok((user, writer))
}

#[laravel::test]
async fn a_writer_sees_their_profile_in_the_form(app: Application) -> laravel::Result<()> {
    let (user, _) = writer().await?;

    app.get("/writer-profile/edit")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writer-profile/Edit")
        .equals("writer.pen_name", "Ada Quill")
        .equals("writer.slug", "ada-quill")
        .equals("writer.bio", "Writes about lighthouses and the sea.")
        .equals("auth.user.is_writer", true);

    Ok(())
}

#[laravel::test]
async fn a_writer_can_change_their_profile(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;

    app.put("/writer-profile")
        .acting_as(&user)
        .form([("pen_name", "Ada Inkwell"), ("bio", "Now writes about mountains.")])
        .await
        .assert_redirect_to("/writer-profile/edit")
        .assert_session_has("status", "Your writer profile is saved.");

    app.assert_database_has(
        "writers",
        json!({
            "id": writer.id,
            "pen_name": "Ada Inkwell",
            "slug": "ada-quill",
            "bio": "Now writes about mountains.",
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_writer_can_clear_their_bio(app: Application) -> laravel::Result<()> {
    let (user, mut writer) = writer().await?;

    app.put("/writer-profile")
        .acting_as(&user)
        .form([("pen_name", "Ada Quill"), ("bio", "")])
        .await
        .assert_redirect_to("/writer-profile/edit");

    writer.refresh().await?;

    assert_eq!(writer.bio, None);

    Ok(())
}

#[laravel::test]
async fn a_profile_needs_a_pen_name(app: Application) -> laravel::Result<()> {
    let (user, mut writer) = writer().await?;

    app.put("/writer-profile")
        .acting_as(&user)
        .from("/writer-profile/edit")
        .form([("pen_name", ""), ("bio", "Now writes about mountains.")])
        .await
        .assert_invalid(&["pen_name"]);

    writer.refresh().await?;

    assert_eq!(writer.pen_name, "Ada Quill");

    Ok(())
}

#[laravel::test]
async fn a_writer_only_changes_their_own_profile(app: Application) -> laravel::Result<()> {
    let (user, _) = writer().await?;
    let mut other = create!(Writer::factory() { pen_name: "Someone Else" }).await?;

    app.put("/writer-profile")
        .acting_as(&user)
        .form([("pen_name", "Ada Inkwell")])
        .await
        .assert_redirect();

    other.refresh().await?;

    assert_eq!(other.pen_name, "Someone Else");

    Ok(())
}

#[laravel::test]
async fn readers_cannot_open_the_writer_profile(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;

    app.get("/writer-profile/edit")
        .acting_as(&reader)
        .await
        .assert_forbidden();
    app.put("/writer-profile")
        .acting_as(&reader)
        .form([("pen_name", "Ada Inkwell")])
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_the_login_page(app: Application) {
    app.get("/writer-profile/edit").await.assert_redirect_to("/login");
}
