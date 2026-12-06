use app::models::{Chapter, Contribution, Goal, Role, Share, Story, User, Writer};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use spatie_permission::HasRoles;

/// A writer and their story The Lighthouse, with one chapter that is out.
async fn story() -> laravel::Result<(User, Story)> {
    let user = User::factory().create().await?;
    user.assign_role(Role::Writer).await?;

    let writer = create!(Writer::factory() { user: &user, pen_name: "Ada Quill" }).await?;
    let story = create!(Story::factory() { writer: &writer, title: "The Lighthouse" }).await?;
    chapter(&story, 1, "The first night", Some(-1)).await?;

    Ok((user, story))
}

/// A chapter that came out, or comes out, this many days from now. Without a number it is a draft.
async fn chapter(story: &Story, position: i32, title: &str, out_in_days: Option<i64>) -> laravel::Result<Chapter> {
    create!(Chapter::factory() {
        story: story,
        position: position,
        title: title,
        published_at: out_in_days.map(|days| laravel::now().plus(days.days()).timestamp()),
    })
    .await
}

/// A goal that readers brought together.
async fn reached(story: &Story, position: i32, title: &str) -> laravel::Result<Goal> {
    create!(Goal::factory() {
        story: story,
        position: position,
        title: title,
        funded_at: Some(laravel::now().timestamp()),
    })
    .await
}

async fn link(goal: &Goal, chapter: &Chapter) -> laravel::Result<()> {
    update!(Goal::query().filter(Goal::id.eq(goal.id)) { chapter_id: Some(chapter.id) }).await?;

    Ok(())
}

/// Money that counts for a goal, from someone with this name and this address for the receipt.
async fn given(goal: &Goal, name: Option<&str>, email: &str) -> laravel::Result<Contribution> {
    let contribution = create!(Contribution::factory() {
        story_id: goal.story_id,
        name: name.map(String::from),
        email: email,
    })
    .await?;

    create!(Share {
        contribution_id: contribution.id,
        goal_id: goal.id,
        amount: 500_u32,
    })
    .await?;

    Ok(contribution)
}

fn chapter_of(story: &Story, goal: &Goal) -> String {
    format!("/writing/stories/{}/goals/{}/chapter", story.id, goal.id)
}

#[laravel::test]
async fn a_writer_says_which_chapter_came_from_a_reached_goal(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let goal = reached(&story, 1, "An extra chapter").await?;
    let extra = chapter(&story, 2, "The storm", None).await?;

    app.get(format!("/writing/stories/{}/goals/{}/edit", story.id, goal.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("goal.chapter_id", json!(null))
        .has_count("chapters", 2)
        .equals("chapters.1.id", extra.id)
        .equals("chapters.1.title", "The storm");

    app.put(chapter_of(&story, &goal))
        .acting_as(&user)
        .json(json!({ "chapter": extra.id }))
        .await
        .assert_redirect_to(format!("/writing/stories/{}/goals", story.id));

    app.assert_database_has("goals", json!({ "id": goal.id, "chapter_id": extra.id }))
        .await;

    app.get(format!("/writing/stories/{}/goals", story.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("goals.0.chapter.title", "The storm")
        .equals("goals.0.chapter.state", "draft");

    app.put(chapter_of(&story, &goal))
        .acting_as(&user)
        .json(json!({ "chapter": "" }))
        .await
        .assert_redirect_to(format!("/writing/stories/{}/goals", story.id));

    app.assert_database_has("goals", json!({ "id": goal.id, "chapter_id": null }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_goal_gets_no_chapter_before_readers_brought_it_together(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let goal = create!(Goal::factory() { story: &story }).await?;
    let extra = chapter(&story, 2, "The storm", None).await?;

    app.get(format!("/writing/stories/{}/goals/{}/edit", story.id, goal.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("chapters", json!(null));

    app.put(chapter_of(&story, &goal))
        .acting_as(&user)
        .json(json!({ "chapter": extra.id }))
        .await
        .assert_invalid(&["chapter"]);

    app.assert_database_has("goals", json!({ "id": goal.id, "chapter_id": null }))
        .await;

    Ok(())
}

#[laravel::test]
async fn the_chapter_of_a_goal_is_a_chapter_of_its_story_that_no_other_goal_has(
    app: Application,
) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let first = reached(&story, 1, "An extra chapter").await?;
    let second = reached(&story, 2, "A side story").await?;
    let taken = chapter(&story, 2, "The storm", None).await?;
    link(&first, &taken).await?;
    let elsewhere = Chapter::factory().create().await?;

    app.get(format!("/writing/stories/{}/goals/{}/edit", story.id, second.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("chapters", 1)
        .equals("chapters.0.title", "The first night");

    for chapter in [taken.id, elsewhere.id] {
        app.put(chapter_of(&story, &second))
            .acting_as(&user)
            .json(json!({ "chapter": chapter }))
            .await
            .assert_invalid(&["chapter"]);
    }

    app.assert_database_has("goals", json!({ "id": second.id, "chapter_id": null }))
        .await;

    // Saving the chapter a goal already has changes nothing.
    app.put(chapter_of(&story, &first))
        .acting_as(&user)
        .json(json!({ "chapter": taken.id }))
        .await
        .assert_redirect_to(format!("/writing/stories/{}/goals", story.id));

    Ok(())
}

#[laravel::test]
async fn the_chapter_of_a_goal_is_for_the_writer_of_the_story(app: Application) -> laravel::Result<()> {
    let (_, story) = story().await?;
    let goal = reached(&story, 1, "An extra chapter").await?;
    let extra = chapter(&story, 2, "The storm", None).await?;
    let (another_writer, another_story) = self::story().await?;

    app.put(chapter_of(&story, &goal))
        .form([("chapter", extra.id.to_string())])
        .await
        .assert_redirect_to("/login");

    app.put(chapter_of(&story, &goal))
        .acting_as(&another_writer)
        .json(json!({ "chapter": extra.id }))
        .await
        .assert_forbidden();

    app.put(chapter_of(&another_story, &goal))
        .acting_as(&another_writer)
        .json(json!({ "chapter": extra.id }))
        .await
        .assert_not_found();

    app.assert_database_has("goals", json!({ "id": goal.id, "chapter_id": null }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_reached_goal_shows_as_in_progress_until_its_chapter_is_out(app: Application) -> laravel::Result<()> {
    let (_, story) = story().await?;
    let slug = story.slug.clone().unwrap_or_default();
    let out = reached(&story, 1, "A map").await?;
    link(&out, &chapter(&story, 2, "The map room", Some(-1)).await?).await?;
    reached(&story, 2, "An extra chapter").await?;
    let planned = reached(&story, 3, "A side story").await?;
    link(&planned, &chapter(&story, 3, "The storm", Some(2)).await?).await?;
    let written = reached(&story, 4, "An epilogue").await?;
    link(&written, &chapter(&story, 4, "Years later", None).await?).await?;
    create!(Goal::factory() { story: &story, position: 5, title: "A prequel" }).await?;

    app.get(format!("/stories/{slug}"))
        .await
        .assert_inertia()
        .has_count("awaited_goals", 3)
        .equals("awaited_goals.0.title", "An extra chapter")
        .equals("awaited_goals.1.title", "A side story")
        .equals("awaited_goals.2.title", "An epilogue");

    Ok(())
}

#[laravel::test]
async fn a_chapter_that_came_from_a_goal_thanks_the_readers_who_gave(app: Application) -> laravel::Result<()> {
    let (_, story) = story().await?;
    let slug = story.slug.clone().unwrap_or_default();
    let goal = reached(&story, 1, "An extra chapter").await?;
    let extra = chapter(&story, 2, "The storm", Some(-1)).await?;
    link(&goal, &extra).await?;

    let reader = User::factory().create().await?;
    let named = given(&goal, Some("Grace Hopper"), "grace@example.com").await?;
    update!(Contribution::query().filter(Contribution::id.eq(named.id)) { user_id: Some(reader.id) }).await?;
    given(&goal, None, "quiet@example.com").await?;
    given(&goal, Some("Alan Turing"), "alan@example.com").await?;
    // The same people gave once more.
    let again = given(&goal, Some("Grace Hopper"), "grace@example.com").await?;
    update!(Contribution::query().filter(Contribution::id.eq(again.id)) { user_id: Some(reader.id) }).await?;
    given(&goal, None, "Alan@example.com").await?;
    given(&goal, None, "quiet@example.com").await?;
    // Someone who gave to another goal is not thanked here.
    given(
        &reached(&story, 2, "A side story").await?,
        Some("Mary Shelley"),
        "mary@example.com",
    )
    .await?;

    app.get(format!("/stories/{slug}/chapters/{}", extra.id))
        .await
        .assert_inertia()
        .equals("credits.names", json!(["Grace Hopper", "Alan Turing"]))
        .equals("credits.unnamed", 1);

    Ok(())
}

#[laravel::test]
async fn a_chapter_that_came_from_no_goal_thanks_nobody(app: Application) -> laravel::Result<()> {
    let (_, story) = story().await?;
    let slug = story.slug.clone().unwrap_or_default();
    let first = story.chapters().first_or_fail().await?;

    app.get(format!("/stories/{slug}/chapters/{}", first.id))
        .await
        .assert_inertia()
        .equals("credits", json!(null));

    Ok(())
}

#[laravel::test]
async fn a_goal_whose_chapter_is_deleted_waits_for_a_chapter_again(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let goal = reached(&story, 1, "An extra chapter").await?;
    let extra = chapter(&story, 2, "The storm", None).await?;
    link(&goal, &extra).await?;

    app.delete(format!("/writing/stories/{}/chapters/{}", story.id, extra.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/writing/stories/{}", story.id));

    app.assert_database_has("goals", json!({ "id": goal.id, "chapter_id": null }))
        .await;

    Ok(())
}
