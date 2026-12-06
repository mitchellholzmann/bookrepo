use app::models::{AccessGrant, Post, Role, SiteSettings, Tier, User, Writer};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use spatie_permission::HasRoles;

const BODY: &str =
    "<p>The lamp went out. Nobody on the island saw who had climbed the stairs that night, or why they left.</p>";

fn days_ago(days: i64) -> Option<Timestamp> {
    Some(laravel::now().minus(days.days()).timestamp())
}

/// A writer with the tiers Reader and Patron.
async fn writer() -> laravel::Result<(User, Writer, [Tier; 2])> {
    let user = User::factory().create().await?;
    user.assign_role(Role::Writer).await?;

    let writer = create!(Writer::factory() { user: &user, pen_name: "Ada Quill" }).await?;
    let reader = create!(Tier::factory() { writer: &writer, name: "Reader", level: 1 }).await?;
    let patron = create!(Tier::factory() { writer: &writer, name: "Patron", level: 2 }).await?;

    Ok((user, writer, [reader, patron]))
}

async fn post_for(writer: &Writer, tier: &Tier, title: &str) -> laravel::Result<Post> {
    create!(Post::factory() {
        writer: writer,
        title: title,
        body: BODY,
        published_at: days_ago(1),
        minimum_tier_id: Some(tier.id),
    })
    .await
}

async fn reader_with(tier: &Tier) -> laravel::Result<User> {
    let reader = User::factory().create().await?;
    create!(AccessGrant::factory() { user: &reader, tier: tier }).await?;

    Ok(reader)
}

#[laravel::test]
async fn a_post_kept_for_a_tier_is_closed_to_guests(app: Application) -> laravel::Result<()> {
    let (_, writer, [_, patron_tier]) = writer().await?;
    post_for(&writer, &patron_tier, "Behind the scenes").await?;

    app.get("/blog/behind-the-scenes")
        .await
        .assert_ok()
        .assert_inertia()
        .component("posts/Locked")
        .equals("post.title", "Behind the scenes")
        .equals("post.preview", "The lamp went out.")
        .missing("post.body")
        .equals("writer.pen_name", "Ada Quill")
        .equals("tier", "Patron");

    Ok(())
}

#[laravel::test]
async fn a_post_kept_for_a_tier_opens_to_that_tier_and_the_tiers_above_it(app: Application) -> laravel::Result<()> {
    let (_, writer, [reader_tier, patron_tier]) = writer().await?;
    post_for(&writer, &reader_tier, "For readers").await?;
    post_for(&writer, &patron_tier, "For patrons").await?;
    let without_a_tier = User::factory().create().await?;
    let reader = reader_with(&reader_tier).await?;
    let patron = reader_with(&patron_tier).await?;
    let of_another_writer = reader_with(&Tier::factory().create().await?).await?;

    for user in [&without_a_tier, &of_another_writer] {
        app.get("/blog/for-readers")
            .acting_as(user)
            .await
            .assert_inertia()
            .component("posts/Locked")
            .equals("tier", "Reader");
    }

    app.get("/blog/for-readers")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .component("posts/Show")
        .equals("post.body", BODY);
    app.get("/blog/for-patrons")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .component("posts/Locked")
        .equals("tier", "Patron")
        .missing("post.body");

    for address in ["/blog/for-readers", "/blog/for-patrons"] {
        app.get(address)
            .acting_as(&patron)
            .await
            .assert_inertia()
            .component("posts/Show");
    }

    Ok(())
}

#[laravel::test]
async fn a_grant_that_has_ended_no_longer_opens_a_post(app: Application) -> laravel::Result<()> {
    let (_, writer, [_, patron_tier]) = writer().await?;
    post_for(&writer, &patron_tier, "Behind the scenes").await?;
    let reader = User::factory().create().await?;
    create!(AccessGrant::factory() {
        user: &reader,
        tier: &patron_tier,
        ends_at: days_ago(1),
    })
    .await?;

    app.get("/blog/behind-the-scenes")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .component("posts/Locked");

    Ok(())
}

#[laravel::test]
async fn the_writer_and_admins_read_every_post(app: Application) -> laravel::Result<()> {
    let (owner, writer, [_, patron_tier]) = writer().await?;
    post_for(&writer, &patron_tier, "Behind the scenes").await?;
    let admin = User::factory().create().await?;
    admin.assign_role(Role::Admin).await?;

    for user in [&owner, &admin] {
        app.get("/blog/behind-the-scenes")
            .acting_as(user)
            .await
            .assert_inertia()
            .component("posts/Show");
    }

    Ok(())
}

#[laravel::test]
async fn lists_of_posts_name_the_tier_a_post_is_kept_for(app: Application) -> laravel::Result<()> {
    let (_, writer, [_, patron_tier]) = writer().await?;
    post_for(&writer, &patron_tier, "Behind the scenes").await?;
    create!(Post::factory() {
        writer: &writer,
        title: "Welcome",
        published_at: days_ago(3),
    })
    .await?;
    let mut settings = SiteSettings::current().await?;
    update!(settings {
        primary_writer: &writer
    })
    .await?;

    app.get("/blog")
        .await
        .assert_inertia()
        .has_count("posts.data", 2)
        .equals("posts.data.0.title", "Behind the scenes")
        .equals("posts.data.0.tier", "Patron")
        .equals("posts.data.1.tier", json!(null));
    app.get("/")
        .await
        .assert_inertia()
        .has_count("posts", 2)
        .equals("posts.0.tier", "Patron")
        .equals("posts.1.tier", json!(null));

    Ok(())
}

#[laravel::test]
async fn a_writer_chooses_who_can_read_a_post(app: Application) -> laravel::Result<()> {
    let (user, _, [reader_tier, patron_tier]) = writer().await?;

    app.get("/writing/posts/create")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("tiers", 2)
        .equals("tiers.0.id", reader_tier.id)
        .equals("tiers.1.name", "Patron");
    app.post("/writing/posts")
        .acting_as(&user)
        .form([
            ("title", "Behind the scenes"),
            ("state", "published"),
            ("minimum_tier_id", &patron_tier.id.to_string()),
        ])
        .await
        .assert_redirect();

    let mut post = Post::query().first_or_fail().await?;
    assert_eq!(post.minimum_tier_id, Some(patron_tier.id));

    app.get(format!("/writing/posts/{}/edit", post.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("post.minimum_tier_id", patron_tier.id)
        .has_count("tiers", 2);
    app.get("/writing/posts")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("posts.0.minimum_tier", "Patron");

    app.put(format!("/writing/posts/{}", post.id))
        .acting_as(&user)
        .form([
            ("title", "Behind the scenes"),
            ("state", "published"),
            ("minimum_tier_id", ""),
        ])
        .await
        .assert_redirect();

    post.refresh().await?;
    assert_eq!(post.minimum_tier_id, None);

    app.get("/writing/posts")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("posts.0.minimum_tier", json!(null));

    Ok(())
}

#[laravel::test]
async fn a_post_can_be_kept_for_a_tier_of_its_writer_only(app: Application) -> laravel::Result<()> {
    let (user, writer, _) = writer().await?;
    let of_another_writer = Tier::factory().create().await?;
    let post = create!(Post::factory() { writer: &writer }).await?;
    let tier = of_another_writer.id.to_string();

    app.post("/writing/posts")
        .acting_as(&user)
        .from("/writing/posts/create")
        .form([("title", "Behind the scenes"), ("minimum_tier_id", &tier)])
        .await
        .assert_invalid(&["minimum_tier_id"]);
    app.put(format!("/writing/posts/{}", post.id))
        .acting_as(&user)
        .from(&format!("/writing/posts/{}/edit", post.id))
        .form([("title", "Behind the scenes"), ("minimum_tier_id", &tier)])
        .await
        .assert_invalid(&["minimum_tier_id"]);

    app.assert_database_count("posts", 1).await;
    app.assert_database_has("posts", json!({ "id": post.id, "minimum_tier_id": null }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_tier_cannot_be_deleted_while_posts_are_kept_for_it(app: Application) -> laravel::Result<()> {
    let (user, writer, [reader_tier, patron_tier]) = writer().await?;
    post_for(&writer, &patron_tier, "Behind the scenes").await?;

    app.get(format!("/writing/tiers/{}/edit", patron_tier.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("in_use", true);
    app.delete(format!("/writing/tiers/{}", patron_tier.id))
        .acting_as(&user)
        .from(&format!("/writing/tiers/{}/edit", patron_tier.id))
        .await
        .assert_invalid(&["tier"]);

    app.assert_model_exists(&patron_tier).await;

    app.delete(format!("/writing/tiers/{}", reader_tier.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    app.assert_model_missing(&reader_tier).await;

    Ok(())
}
