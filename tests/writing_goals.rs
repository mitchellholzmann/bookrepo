use app::models::{Goal, Role, Story, User, Writer};
use laravel::model::create;
use laravel::testing::prelude::*;
use spatie_permission::HasRoles;

/// A writer and their story The Lighthouse.
async fn story() -> laravel::Result<(User, Story)> {
    let user = User::factory().create().await?;
    user.assign_role(Role::Writer).await?;

    let writer = create!(Writer::factory() { user: &user }).await?;
    let story = create!(Story::factory() { writer: &writer, title: "The Lighthouse" }).await?;

    Ok((user, story))
}

async fn goal(story: &Story, position: i32, title: &str) -> laravel::Result<Goal> {
    create!(Goal::factory() { story: story, position: position, title: title }).await
}

#[laravel::test]
async fn a_writer_sees_the_goals_of_a_story_in_the_order_of_the_queue(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    goal(&story, 2, "A side story").await?;
    create!(Goal::factory() {
        story: &story,
        position: 1,
        title: "An extra chapter",
        description: Some("One more this month.".to_string()),
        target: 5000_u32,
        minimum: 500_u32,
        currency: "eur",
    })
    .await?;
    Goal::factory().create().await?;

    app.get(format!("/writing/stories/{}/goals", story.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/goals/Index")
        .equals("story.title", "The Lighthouse")
        .has_count("goals", 2)
        .equals("goals.0.title", "An extra chapter")
        .equals("goals.0.description", "One more this month.")
        .equals("goals.0.target", 5000)
        .equals("goals.0.minimum", 500)
        .equals("goals.0.currency", "eur")
        .equals("goals.1.title", "A side story");

    Ok(())
}

#[laravel::test]
async fn a_new_goal_goes_to_the_end_of_the_queue(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    goal(&story, 3, "An extra chapter").await?;
    let goals = format!("/writing/stories/{}/goals", story.id);

    app.get(format!("{goals}/create"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/goals/Create")
        .equals("currency", "usd");

    app.post(&goals)
        .acting_as(&user)
        .form([
            ("title", "A side story"),
            ("description", "About the keeper's first winter."),
            ("target", "75,50"),
            ("minimum", "5"),
        ])
        .await
        .assert_redirect_to(&goals)
        .assert_session_has("status", "The goal is added.");

    app.assert_database_has(
        "goals",
        json!({
            "story_id": story.id,
            "position": 4,
            "title": "A side story",
            "description": "About the keeper's first winter.",
            "target": 7550,
            "minimum": 500,
            "currency": "usd",
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_goal_without_a_smallest_contribution_takes_the_lowest_amount_of_the_site(
    app: Application,
) -> laravel::Result<()> {
    let (user, story) = story().await?;

    app.post(format!("/writing/stories/{}/goals", story.id))
        .acting_as(&user)
        .form([("title", "An extra chapter"), ("target", "50")])
        .await
        .assert_session_has("status", "The goal is added.");

    app.assert_database_has("goals", json!({ "story_id": story.id, "target": 5000, "minimum": 100 }))
        .await;

    Ok(())
}

#[laravel::test]
async fn the_amounts_of_a_goal_have_to_make_sense(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let goals = format!("/writing/stories/{}/goals", story.id);

    for (target, minimum, refused) in [
        ("", "5", "target"),
        ("fifty", "5", "target"),
        ("0.50", "", "target"),
        ("100000", "5", "target"),
        ("50", "0.50", "minimum"),
        ("50", "50.01", "minimum"),
        ("50", "a little", "minimum"),
    ] {
        app.post(&goals)
            .acting_as(&user)
            .form([("title", "An extra chapter"), ("target", target), ("minimum", minimum)])
            .await
            .assert_invalid(&[refused]);
    }

    app.post(&goals)
        .acting_as(&user)
        .form([("title", ""), ("target", "50")])
        .await
        .assert_invalid(&["title"]);

    assert_eq!(Goal::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_writer_changes_a_goal(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let goal = goal(&story, 1, "An extra chapter").await?;
    let goals = format!("/writing/stories/{}/goals", story.id);

    app.get(format!("{goals}/{}/edit", goal.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/goals/Edit")
        .equals("goal.title", "An extra chapter")
        .equals("goal.target", 5000)
        .equals("goal.minimum", 100);

    app.put(format!("{goals}/{}", goal.id))
        .acting_as(&user)
        .form([("title", "Two extra chapters"), ("target", "90"), ("minimum", "2.50")])
        .await
        .assert_redirect_to(&goals)
        .assert_session_has("status", "The goal is saved.");

    app.assert_database_has(
        "goals",
        json!({
            "id": goal.id,
            "position": 1,
            "title": "Two extra chapters",
            "description": null,
            "target": 9000,
            "minimum": 250,
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_writer_deletes_a_goal(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let goal = goal(&story, 1, "An extra chapter").await?;
    let goals = format!("/writing/stories/{}/goals", story.id);

    app.delete(format!("{goals}/{}", goal.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(&goals)
        .assert_session_has("status", "The goal is deleted.");

    app.assert_database_missing("goals", json!({ "id": goal.id })).await;

    Ok(())
}

#[laravel::test]
async fn a_writer_puts_the_goals_of_a_story_in_another_order(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let chapter = goal(&story, 1, "An extra chapter").await?;
    let side_story = goal(&story, 2, "A side story").await?;
    let map = goal(&story, 5, "A map").await?;
    let elsewhere = Goal::factory().create().await?;
    let order = format!("/writing/stories/{}/goal-order", story.id);

    app.put(&order)
        .acting_as(&user)
        .json(json!({ "goals": [map.id, chapter.id, side_story.id] }))
        .await
        .assert_redirect_to(format!("/writing/stories/{}/goals", story.id));

    app.assert_database_has("goals", json!({ "id": map.id, "position": 1 }))
        .await;
    app.assert_database_has("goals", json!({ "id": chapter.id, "position": 2 }))
        .await;
    app.assert_database_has("goals", json!({ "id": side_story.id, "position": 3 }))
        .await;

    for goals in [
        json!([map.id, chapter.id]),
        json!([map.id, map.id, chapter.id, side_story.id]),
        json!([map.id, chapter.id, side_story.id, elsewhere.id]),
    ] {
        app.put(&order)
            .acting_as(&user)
            .json(json!({ "goals": goals }))
            .await
            .assert_invalid(&["goals"]);
    }

    app.assert_database_has("goals", json!({ "id": map.id, "position": 1 }))
        .await;

    Ok(())
}

#[laravel::test]
async fn the_goals_of_a_story_are_for_its_writer(app: Application) -> laravel::Result<()> {
    let (_, story) = story().await?;
    let (another_writer, another_story) = self::story().await?;
    let reader = User::factory().create().await?;
    let goal = goal(&story, 1, "An extra chapter").await?;
    let goals = format!("/writing/stories/{}/goals", story.id);
    let form = [("title", "Mine now"), ("target", "50")];

    app.get(&goals).await.assert_redirect_to("/login");
    app.get(&goals).acting_as(&reader).await.assert_forbidden();

    app.get(&goals).acting_as(&another_writer).await.assert_forbidden();
    app.get(format!("{goals}/create"))
        .acting_as(&another_writer)
        .await
        .assert_forbidden();
    app.post(&goals)
        .acting_as(&another_writer)
        .form(form)
        .await
        .assert_forbidden();
    app.get(format!("{goals}/{}/edit", goal.id))
        .acting_as(&another_writer)
        .await
        .assert_forbidden();
    app.put(format!("{goals}/{}", goal.id))
        .acting_as(&another_writer)
        .form(form)
        .await
        .assert_forbidden();
    app.delete(format!("{goals}/{}", goal.id))
        .acting_as(&another_writer)
        .await
        .assert_forbidden();
    app.put(format!("/writing/stories/{}/goal-order", story.id))
        .acting_as(&another_writer)
        .json(json!({ "goals": [goal.id] }))
        .await
        .assert_forbidden();

    // A goal is reached through its own story only.
    app.get(format!("/writing/stories/{}/goals/{}/edit", another_story.id, goal.id))
        .acting_as(&another_writer)
        .await
        .assert_not_found();

    app.assert_database_has("goals", json!({ "id": goal.id, "title": "An extra chapter" }))
        .await;

    Ok(())
}
