use app::models::Writer;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_writer_has_a_public_page(app: Application) -> laravel::Result<()> {
    let writer = create!(Writer::factory() {
        pen_name: "Ada Quill",
        bio: "Writes about lighthouses and the sea.",
    })
    .await?;

    assert_eq!(writer.slug.as_deref(), Some("ada-quill"));

    app.get("/writers/ada-quill")
        .await
        .assert_ok()
        .assert_inertia()
        .component("writers/Show")
        .equals("writer.pen_name", "Ada Quill")
        .equals("writer.bio", "Writes about lighthouses and the sea.");

    Ok(())
}

#[laravel::test]
async fn an_unknown_writer_is_not_found(app: Application) {
    app.get("/writers/nobody").await.assert_not_found();
}

#[laravel::test]
async fn writers_with_the_same_pen_name_get_their_own_page(_app: Application) -> laravel::Result<()> {
    let first = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let second = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;

    assert_eq!(first.slug.as_deref(), Some("ada-quill"));
    assert_eq!(second.slug.as_deref(), Some("ada-quill-1"));

    Ok(())
}

#[laravel::test]
async fn the_page_keeps_its_address_when_the_pen_name_changes(app: Application) -> laravel::Result<()> {
    let mut writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;

    update!(writer {
        pen_name: "Ada Inkwell"
    })
    .await?;

    app.get("/writers/ada-quill")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("writer.pen_name", "Ada Inkwell");

    Ok(())
}

#[laravel::test]
async fn deleting_an_account_removes_its_writer_profile(app: Application) -> laravel::Result<()> {
    let writer = Writer::factory().create().await?;

    writer.user().first_or_fail().await?.delete().await?;

    app.assert_database_empty("writers").await;

    Ok(())
}
