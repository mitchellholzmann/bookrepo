use app::models::{Chapter, Post, SiteSettings, Story, Writer};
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

#[laravel::test]
async fn the_home_page_lists_the_stories_of_its_writer_that_can_be_read(app: Application) -> laravel::Result<()> {
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let story = create!(Story::factory() { writer: &writer, title: "The Lighthouse" }).await?;
    let draft = create!(Story::factory() { writer: &writer, title: "The Drawer" }).await?;
    create!(Chapter::factory() {
        story: &story,
        published_at: Some(laravel::now().minus(1.day()).timestamp()),
    })
    .await?;
    create!(Chapter::factory() { story: &draft }).await?;
    let mut settings = SiteSettings::current().await?;
    update!(settings {
        primary_writer: &writer
    })
    .await?;

    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("stories", 1)
        .equals("stories.0.title", "The Lighthouse")
        .equals("stories.0.slug", "the-lighthouse");

    Ok(())
}

#[laravel::test]
async fn the_home_page_lists_the_three_newest_posts_of_its_writer(app: Application) -> laravel::Result<()> {
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    for (title, days) in [
        ("Welcome", 9),
        ("A new cover", 2),
        ("The first book", 6),
        ("On holiday", 4),
    ] {
        create!(Post::factory() {
            writer: &writer,
            title: title,
            published_at: Some(laravel::now().minus(days.days()).timestamp()),
        })
        .await?;
    }
    create!(Post::factory() { writer: &writer, title: "Loose notes" }).await?;
    create!(Post::factory() {
        title: "From someone else",
        published_at: Some(laravel::now().minus(1.day()).timestamp()),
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
        .has_count("posts", 3)
        .equals("posts.0.title", "A new cover")
        .equals("posts.0.slug", "a-new-cover")
        .equals("posts.1.title", "On holiday")
        .equals("posts.2.title", "The first book");

    Ok(())
}
