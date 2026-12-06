use app::http::handlers::stories::followers;
use app::models::{Chapter, Story, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::url;

async fn story_that_is_out(title: &str) -> laravel::Result<Story> {
    let story = create!(Story::factory() { title: title }).await?;
    create!(Chapter::factory() {
        story: &story,
        published_at: Some(laravel::now().minus(1.day()).timestamp()),
    })
    .await?;

    Ok(story)
}

#[laravel::test]
async fn a_reader_can_follow_a_story(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let story = story_that_is_out("The Lighthouse").await?;

    app.get("/stories/the-lighthouse")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("following", false);

    app.post("/stories/the-lighthouse/follow")
        .acting_as(&reader)
        .await
        .assert_redirect_to("/stories/the-lighthouse")
        .assert_session_has("status", "You now follow The Lighthouse.");

    app.assert_database_has("follows", json!({ "user_id": reader.id, "story_id": story.id }))
        .await;

    app.get("/stories/the-lighthouse")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("following", true);

    Ok(())
}

#[laravel::test]
async fn following_a_story_twice_keeps_one_follow(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    story_that_is_out("The Lighthouse").await?;

    for _ in 0..2 {
        app.post("/stories/the-lighthouse/follow")
            .acting_as(&reader)
            .await
            .assert_redirect_to("/stories/the-lighthouse");
    }

    app.assert_database_count("follows", 1).await;

    Ok(())
}

#[laravel::test]
async fn a_reader_can_stop_following_a_story(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let other = User::factory().create().await?;
    let story = story_that_is_out("The Lighthouse").await?;
    reader.followed_stories().attach(&story).await?;
    other.followed_stories().attach(&story).await?;

    app.delete("/stories/the-lighthouse/follow")
        .acting_as(&reader)
        .await
        .assert_redirect_to("/stories/the-lighthouse")
        .assert_session_has("status", "You no longer follow The Lighthouse.");

    app.assert_database_missing("follows", json!({ "user_id": reader.id }))
        .await;
    app.assert_database_has("follows", json!({ "user_id": other.id, "story_id": story.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_story_that_cannot_be_read_cannot_be_followed(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let story = create!(Story::factory() { title: "The Drawer" }).await?;
    create!(Chapter::factory() { story: &story }).await?;

    app.post("/stories/the-drawer/follow")
        .acting_as(&reader)
        .await
        .assert_not_found();

    app.assert_database_count("follows", 0).await;

    Ok(())
}

#[laravel::test]
async fn a_guest_is_sent_to_the_login_page_and_follows_nothing(app: Application) -> laravel::Result<()> {
    story_that_is_out("The Lighthouse").await?;

    app.get("/stories/the-lighthouse")
        .await
        .assert_inertia()
        .equals("following", json!(null));

    app.post("/stories/the-lighthouse/follow")
        .await
        .assert_redirect_to("/login");
    app.get("/following").await.assert_redirect_to("/login");

    app.assert_database_count("follows", 0).await;

    Ok(())
}

#[laravel::test]
async fn a_reader_sees_the_stories_they_follow(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let other = User::factory().create().await?;
    let lighthouse = story_that_is_out("The Lighthouse").await?;
    let harbour = story_that_is_out("The Harbour").await?;
    let orchard = story_that_is_out("The Orchard").await?;
    reader.followed_stories().attach([&lighthouse, &harbour]).await?;
    other.followed_stories().attach(&orchard).await?;

    app.get("/following")
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .component("following/Index")
        .has_count("stories", 2)
        .equals("stories.0.title", "The Harbour")
        .equals("stories.0.slug", "the-harbour")
        .equals("stories.1.title", "The Lighthouse");

    Ok(())
}

#[laravel::test]
async fn a_followed_story_that_can_no_longer_be_read_is_left_out(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let story = story_that_is_out("The Lighthouse").await?;
    reader.followed_stories().attach(&story).await?;

    story.chapters().delete().await?;

    app.get("/following")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .has_count("stories", 0);

    Ok(())
}

/// The path of the signed link that an email to a follower carries.
fn signed_path(story: &Story, follower: &User) -> laravel::Result<String> {
    let link = url::signed_route(followers::show, (story, follower))?;
    let (_, path) = link.split_once("/stories/").expect("the link points at the story");

    Ok(format!("/stories/{path}"))
}

#[laravel::test]
async fn a_signed_link_lets_a_follower_stop_without_logging_in(app: Application) -> laravel::Result<()> {
    let follower = User::factory().create().await?;
    let story = story_that_is_out("The Lighthouse").await?;
    follower.followed_stories().attach(&story).await?;
    let path = signed_path(&story, &follower)?;

    app.get(&path)
        .await
        .assert_ok()
        .assert_inertia()
        .component("stories/followers/Show")
        .equals("story.title", "The Lighthouse")
        .equals("following", true);

    app.delete(&path)
        .await
        .assert_redirect_to("/")
        .assert_session_has("status", "You no longer follow The Lighthouse.");

    app.assert_database_missing("follows", json!({ "user_id": follower.id }))
        .await;

    app.get(&path).await.assert_inertia().equals("following", false);

    Ok(())
}

#[laravel::test]
async fn a_link_without_a_valid_signature_is_refused(app: Application) -> laravel::Result<()> {
    let follower = User::factory().create().await?;
    let other = User::factory().create().await?;
    let story = story_that_is_out("The Lighthouse").await?;
    follower.followed_stories().attach(&story).await?;
    other.followed_stories().attach(&story).await?;
    let path = format!("/stories/the-lighthouse/followers/{}", follower.id);
    let signature_of_other = signed_path(&story, &other)?
        .split_once('?')
        .map(|(_, query)| query.to_owned())
        .expect("the link is signed");

    app.get(&path).await.assert_forbidden();
    app.delete(&path).await.assert_forbidden();
    app.delete(format!("{path}?{signature_of_other}"))
        .await
        .assert_forbidden();

    app.assert_database_count("follows", 2).await;

    Ok(())
}
