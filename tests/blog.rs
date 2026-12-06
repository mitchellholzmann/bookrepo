use app::models::{Post, Writer};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn days_ago(days: i64) -> Option<Timestamp> {
    Some(laravel::now().minus(days.days()).timestamp())
}

fn in_days(days: i64) -> Option<Timestamp> {
    Some(laravel::now().plus(days.days()).timestamp())
}

async fn post(title: &str, published_at: Option<Timestamp>) -> laravel::Result<Post> {
    create!(Post::factory() {
        title: title,
        published_at: published_at,
    })
    .await
}

#[laravel::test]
async fn anyone_can_open_the_blog_and_sees_the_posts_that_are_out_newest_first(
    app: Application,
) -> laravel::Result<()> {
    post("A new chapter every week", days_ago(1)).await?;
    post("Welcome", days_ago(8)).await?;
    post("Next month", in_days(3)).await?;
    post("Loose notes", None).await?;
    post("The first book is finished", days_ago(4)).await?;

    app.get("/blog")
        .await
        .assert_ok()
        .assert_inertia()
        .component("posts/Index")
        .has_count("posts.data", 3)
        .equals("posts.data.0.title", "A new chapter every week")
        .equals("posts.data.0.slug", "a-new-chapter-every-week")
        .equals("posts.data.1.title", "The first book is finished")
        .equals("posts.data.2.title", "Welcome")
        .missing("posts.data.0.body")
        .equals("posts.prev_page_url", json!(null))
        .equals("posts.next_page_url", json!(null));

    Ok(())
}

#[laravel::test]
async fn the_blog_shows_ten_posts_on_a_page(app: Application) -> laravel::Result<()> {
    for day in 1..=11 {
        post(&format!("Post of {day} days ago"), days_ago(day)).await?;
    }

    app.get("/blog")
        .await
        .assert_inertia()
        .has_count("posts.data", 10)
        .equals("posts.data.9.title", "Post of 10 days ago")
        .equals("posts.prev_page_url", json!(null))
        .has("posts.next_page_url");

    app.get("/blog?page=2")
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("posts.data", 1)
        .equals("posts.data.0.title", "Post of 11 days ago")
        .equals("posts.next_page_url", json!(null));

    Ok(())
}

#[laravel::test]
async fn anyone_can_read_a_post_that_is_out(app: Application) -> laravel::Result<()> {
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    create!(Post::factory() {
        writer: &writer,
        title: "Welcome",
        body: "<p>Glad you are <em>here</em>.</p>",
        published_at: days_ago(1),
    })
    .await?;

    app.get("/blog/welcome")
        .await
        .assert_ok()
        .assert_inertia()
        .component("posts/Show")
        .equals("post.title", "Welcome")
        .equals("post.body", "<p>Glad you are <em>here</em>.</p>")
        .has("post.published_at")
        .equals("writer.pen_name", "Ada Quill")
        .equals("writer.slug", "ada-quill");

    Ok(())
}

#[laravel::test]
async fn a_post_that_is_not_out_is_not_found(app: Application) -> laravel::Result<()> {
    post("Loose notes", None).await?;
    post("Next month", in_days(3)).await?;

    app.get("/blog/loose-notes").await.assert_not_found();
    app.get("/blog/next-month").await.assert_not_found();
    app.get("/blog/never-written").await.assert_not_found();

    app.travel(4.days());

    app.get("/blog/loose-notes").await.assert_not_found();
    app.get("/blog/next-month").await.assert_ok();

    Ok(())
}
