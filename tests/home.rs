use app::models::{SiteSettings, Writer};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_home_page_features_the_primary_writer(app: Application) -> laravel::Result<()> {
    Writer::factory().create().await?;
    let writer = create!(Writer::factory() {
        pen_name: "Ada Quill",
        bio: "Writes about lighthouses and the sea.",
    })
    .await?;
    let mut settings = SiteSettings::current().await?;
    update!(settings {
        primary_writer: &writer
    })
    .await?;

    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Home")
        .equals("writer.pen_name", "Ada Quill")
        .equals("writer.slug", "ada-quill")
        .equals("writer.bio", "Writes about lighthouses and the sea.")
        .equals("writer.avatar_url", json!(null));

    Ok(())
}

#[laravel::test]
async fn the_home_page_works_without_a_primary_writer(app: Application) -> laravel::Result<()> {
    Writer::factory().create().await?;

    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Home")
        .equals("writer", json!(null));

    Ok(())
}
