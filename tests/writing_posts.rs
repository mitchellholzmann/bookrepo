use app::models::{Post, Role, User, Writer};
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
async fn a_writer_sees_their_posts_newest_first(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    app.freeze_second();
    let last_week = laravel::now().minus(7.days()).timestamp();
    create!(Post::factory() { writer: &writer, title: "A slow month", published_at: Some(last_week) }).await?;
    create!(Post::factory() { writer: &writer, title: "Back at the desk" }).await?;
    Post::factory().create().await?;

    app.get("/writing/posts")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/posts/Index")
        .has_count("posts", 2)
        .equals("posts.0.title", "Back at the desk")
        .equals("posts.0.state", "draft")
        .equals("posts.1.title", "A slow month")
        .equals("posts.1.state", "published")
        .equals("posts.1.published_at", last_week.to_string());

    Ok(())
}

#[laravel::test]
async fn a_writer_can_write_a_post(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;

    app.get("/writing/posts/create")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/posts/Create");

    app.post("/writing/posts")
        .acting_as(&user)
        .form([
            ("title", "Back at the desk"),
            (
                "body",
                r#"<p onclick="alert(1)">I am <em>writing</em> again.</p><script>alert(2)</script>"#,
            ),
        ])
        .await
        .assert_redirect_to("/writing/posts")
        .assert_session_has("status", "Your post is created.");

    app.assert_database_has(
        "posts",
        json!({
            "writer_id": writer.id,
            "title": "Back at the desk",
            "slug": "back-at-the-desk",
            "body": "<p>I am <em>writing</em> again.</p>",
            "published_at": null,
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_writer_can_publish_a_post_right_away(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    app.freeze_second();

    app.post("/writing/posts")
        .acting_as(&user)
        .form([
            ("title", "Back at the desk"),
            ("state", "published"),
            ("publish_at", ""),
        ])
        .await
        .assert_redirect();

    let post = writer.posts().first_or_fail().await?;

    assert_eq!(post.published_at, Some(laravel::now().timestamp()));

    Ok(())
}

#[laravel::test]
async fn a_writer_can_schedule_a_post(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    app.freeze_second();
    let friday = laravel::now().plus(3.days()).timestamp();

    app.post("/writing/posts")
        .acting_as(&user)
        .form([
            ("title", "Back at the desk"),
            ("state", "scheduled"),
            ("publish_at", &friday.to_string()),
        ])
        .await
        .assert_redirect();

    let post = writer.posts().first_or_fail().await?;

    assert_eq!(post.published_at, Some(friday));

    app.get(format!("/writing/posts/{}/edit", post.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("post.state", "scheduled")
        .equals("post.published_at", friday.to_string());

    Ok(())
}

#[laravel::test]
async fn a_post_needs_a_title_and_a_scheduled_post_a_time(app: Application) -> laravel::Result<()> {
    let (user, _) = writer().await?;

    app.post("/writing/posts")
        .acting_as(&user)
        .from("/writing/posts/create")
        .form([("title", ""), ("state", "scheduled"), ("publish_at", "")])
        .await
        .assert_invalid(&["title", "publish_at"]);

    app.assert_database_empty("posts").await;

    Ok(())
}

#[laravel::test]
async fn a_writer_sees_their_post_in_the_form(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    let post = create!(Post::factory() {
        writer: &writer,
        title: "Back at the desk",
        body: "<p>I am writing again.</p>",
    })
    .await?;

    app.get(format!("/writing/posts/{}/edit", post.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/posts/Edit")
        .equals("post.id", post.id)
        .equals("post.title", "Back at the desk")
        .equals("post.body", "<p>I am writing again.</p>")
        .equals("post.state", "draft");

    Ok(())
}

#[laravel::test]
async fn a_writer_can_change_their_post(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    app.freeze_second();
    let last_week = laravel::now().minus(7.days()).timestamp();
    let mut post = create!(Post::factory() {
        writer: &writer,
        title: "Back at the desk",
        published_at: Some(last_week),
    })
    .await?;

    app.put(format!("/writing/posts/{}", post.id))
        .acting_as(&user)
        .form([
            ("title", "Back at the desk, for real"),
            ("body", r#"<p style="color: red">Really.</p>"#),
            ("state", "published"),
        ])
        .await
        .assert_redirect_to(format!("/writing/posts/{}/edit", post.id))
        .assert_session_has("status", "Your post is saved.");

    post.refresh().await?;

    assert_eq!(post.title, "Back at the desk, for real");
    assert_eq!(post.slug.as_deref(), Some("back-at-the-desk"));
    assert_eq!(post.body, "<p>Really.</p>");
    assert_eq!(post.published_at, Some(last_week));

    Ok(())
}

#[laravel::test]
async fn a_writer_cannot_change_the_post_of_another_writer(app: Application) -> laravel::Result<()> {
    let (user, _) = writer().await?;
    let mut post = create!(Post::factory() { title: "Not yours" }).await?;

    app.get(format!("/writing/posts/{}/edit", post.id))
        .acting_as(&user)
        .await
        .assert_forbidden();
    app.put(format!("/writing/posts/{}", post.id))
        .acting_as(&user)
        .form([("title", "Stolen"), ("state", "published")])
        .await
        .assert_forbidden();
    app.delete(format!("/writing/posts/{}", post.id))
        .acting_as(&user)
        .await
        .assert_forbidden();

    post.refresh().await?;

    assert_eq!(post.title, "Not yours");
    assert_eq!(post.published_at, None);

    Ok(())
}

#[laravel::test]
async fn a_writer_can_delete_their_post(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    let post = create!(Post::factory() { writer: &writer }).await?;

    app.delete(format!("/writing/posts/{}", post.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/writing/posts")
        .assert_session_has("status", "Your post is deleted.");

    app.assert_model_missing(&post).await;

    Ok(())
}

#[laravel::test]
async fn readers_cannot_open_the_posts_of_a_writer(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;

    app.get("/writing/posts").acting_as(&reader).await.assert_forbidden();
    app.post("/writing/posts")
        .acting_as(&reader)
        .form([("title", "Back at the desk")])
        .await
        .assert_forbidden();

    app.assert_database_empty("posts").await;

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_the_login_page(app: Application) {
    app.get("/writing/posts").await.assert_redirect_to("/login");
}
