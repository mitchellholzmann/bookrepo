use app::models::{Chapter, Role, Story, User, Writer};
use laravel::model::create;
use laravel::testing::prelude::*;
use spatie_permission::HasRoles;

async fn story() -> laravel::Result<(User, Story)> {
    let user = User::factory().create().await?;
    user.assign_role(Role::Writer).await?;

    let writer = create!(Writer::factory() { user: &user }).await?;
    let story = create!(Story::factory() { writer: &writer }).await?;

    Ok((user, story))
}

async fn chapter(story: &Story, position: i32, title: &str) -> laravel::Result<Chapter> {
    create!(Chapter::factory() { story: story, position: position, title: title }).await
}

#[laravel::test]
async fn a_writer_can_put_their_chapters_in_another_order(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let letter = chapter(&story, 1, "The letter").await?;
    let answer = chapter(&story, 4, "The answer").await?;
    let storm = chapter(&story, 9, "The storm").await?;

    app.put(format!("/writing/stories/{}/chapter-order", story.id))
        .acting_as(&user)
        .json(json!({ "chapters": [storm.id, letter.id, answer.id] }))
        .await
        .assert_redirect_to(format!("/writing/stories/{}", story.id));

    app.assert_database_has("chapters", json!({ "id": storm.id, "position": 1 }))
        .await;
    app.assert_database_has("chapters", json!({ "id": letter.id, "position": 2 }))
        .await;
    app.assert_database_has("chapters", json!({ "id": answer.id, "position": 3 }))
        .await;

    app.get(format!("/writing/stories/{}", story.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("chapters.0.title", "The storm")
        .equals("chapters.1.title", "The letter")
        .equals("chapters.2.title", "The answer");

    Ok(())
}

#[laravel::test]
async fn the_order_must_name_every_chapter_of_the_story_once(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let letter = chapter(&story, 1, "The letter").await?;
    let answer = chapter(&story, 2, "The answer").await?;
    let elsewhere = Chapter::factory().create().await?;

    let orders = [
        json!([answer.id]),
        json!([answer.id, answer.id, letter.id]),
        json!([answer.id, letter.id, elsewhere.id]),
        json!([]),
    ];

    for order in orders {
        app.put(format!("/writing/stories/{}/chapter-order", story.id))
            .acting_as(&user)
            .json(json!({ "chapters": order }))
            .await
            .assert_invalid(&["chapters"]);
    }

    app.assert_database_has("chapters", json!({ "id": letter.id, "position": 1 }))
        .await;
    app.assert_database_has("chapters", json!({ "id": answer.id, "position": 2 }))
        .await;
    app.assert_database_has("chapters", json!({ "id": elsewhere.id, "position": 1 }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_writer_cannot_order_the_chapters_of_another_writer(app: Application) -> laravel::Result<()> {
    let (user, _) = story().await?;
    let other = Story::factory().create().await?;
    let letter = chapter(&other, 1, "The letter").await?;
    let answer = chapter(&other, 2, "The answer").await?;

    app.put(format!("/writing/stories/{}/chapter-order", other.id))
        .acting_as(&user)
        .json(json!({ "chapters": [answer.id, letter.id] }))
        .await
        .assert_forbidden();

    app.assert_database_has("chapters", json!({ "id": letter.id, "position": 1 }))
        .await;

    Ok(())
}
