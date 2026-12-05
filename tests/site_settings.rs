use app::models::{SiteSettings, Writer};
use laravel::model::update;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_site_has_one_set_of_settings(app: Application) -> laravel::Result<()> {
    let first = SiteSettings::current().await?;
    let second = SiteSettings::current().await?;

    assert_eq!(first.id, second.id);
    app.assert_database_count("site_settings", 1).await;

    Ok(())
}

#[laravel::test]
async fn deleting_the_primary_writer_leaves_the_site_without_one(_app: Application) -> laravel::Result<()> {
    let writer = Writer::factory().create().await?;
    let mut settings = SiteSettings::current().await?;
    update!(settings {
        primary_writer: &writer
    })
    .await?;

    writer.delete().await?;

    assert_eq!(SiteSettings::current().await?.primary_writer_id, None);

    Ok(())
}
