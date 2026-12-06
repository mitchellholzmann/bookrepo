use app::models::{Chapter, Story, Writer};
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

#[laravel::test]
async fn the_page_of_a_writer_lists_their_stories_that_can_be_read(app: Application) -> laravel::Result<()> {
    let yesterday = Some(laravel::now().minus(1.day()).timestamp());
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let lighthouse = create!(Story::factory() { writer: &writer, title: "The Lighthouse" }).await?;
    let harbour = create!(Story::factory() { writer: &writer, title: "The Harbour" }).await?;
    let unfinished = create!(Story::factory() { writer: &writer, title: "The Drawer" }).await?;
    let other = create!(Story::factory() { title: "Not hers" }).await?;
    create!(Chapter::factory() { story: &lighthouse, published_at: yesterday }).await?;
    create!(Chapter::factory() { story: &harbour, published_at: yesterday }).await?;
    create!(Chapter::factory() { story: &unfinished }).await?;
    create!(Chapter::factory() { story: &other, published_at: yesterday }).await?;

    app.get("/writers/ada-quill")
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("stories", 2)
        .equals("stories.0.title", "The Harbour")
        .equals("stories.0.slug", "the-harbour")
        .equals("stories.0.status", "ongoing")
        .equals("stories.1.title", "The Lighthouse");

    Ok(())
}
