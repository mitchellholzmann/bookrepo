use app::console::announce_chapters;
use app::mail::NewChapters;
use app::models::{Chapter, Story, User, Writer};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn days_ago(days: i64) -> Option<Timestamp> {
    Some(laravel::now().minus(days.days()).timestamp())
}

fn in_days(days: i64) -> Option<Timestamp> {
    Some(laravel::now().plus(days.days()).timestamp())
}

/// A story with a chapter that came out and was announced a week ago, and a reader who follows it.
async fn followed_story() -> laravel::Result<(Story, User)> {
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let story = create!(Story::factory() { writer: &writer, title: "The Lighthouse" }).await?;
    create!(Chapter::factory() {
        story: &story,
        position: 1,
        title: "The letter",
        published_at: days_ago(7),
        announced_at: days_ago(7),
    })
    .await?;

    let follower = create!(User::factory() { email: "reader@example.com" }).await?;
    follower.followed_stories().attach(&story).await?;

    Ok((story, follower))
}

async fn chapter(
    story: &Story,
    position: i32,
    title: &str,
    published_at: Option<Timestamp>,
) -> laravel::Result<Chapter> {
    create!(Chapter::factory() {
        story: story,
        position: position,
        title: title,
        published_at: published_at,
    })
    .await
}

#[laravel::test]
async fn a_follower_gets_an_email_when_a_chapter_comes_out(_app: Application) -> laravel::Result<()> {
    let (story, follower) = followed_story().await?;
    let mut answer = chapter(&story, 2, "The answer", days_ago(0)).await?;
    let mail = mail::fake();

    announce_chapters().await?;

    mail.assert_queued_times::<NewChapters>(1);
    mail.assert_queued_where::<NewChapters>(|queued| {
        queued.has_to("reader@example.com")
            && queued.subject() == "New chapter of The Lighthouse: The answer"
            && queued.html().is_some_and(|html| {
                html.contains("Ada Quill has published a new chapter: The answer.")
                    && html.contains(&format!("/stories/the-lighthouse/chapters/{}", answer.id))
                    && html.contains(&format!("/stories/the-lighthouse/followers/{}?signature=", follower.id))
            })
    });

    answer.refresh().await?;
    assert!(answer.announced_at.is_some());

    announce_chapters().await?;

    mail.assert_queued_times::<NewChapters>(1);

    Ok(())
}

#[laravel::test]
async fn chapters_that_come_out_together_go_in_one_email(_app: Application) -> laravel::Result<()> {
    let (story, _) = followed_story().await?;
    chapter(&story, 3, "The storm", days_ago(0)).await?;
    chapter(&story, 2, "The answer", days_ago(0)).await?;
    let mail = mail::fake();

    announce_chapters().await?;

    mail.assert_queued_times::<NewChapters>(1);
    mail.assert_queued_where::<NewChapters>(|queued| {
        let titles: Vec<_> = queued
            .mailable()
            .chapters
            .iter()
            .map(|chapter| chapter.title.as_str())
            .collect();

        queued.subject() == "2 new chapters of The Lighthouse" && titles == ["The answer", "The storm"]
    });

    Ok(())
}

#[laravel::test]
async fn a_scheduled_chapter_is_announced_once_its_moment_has_passed(app: Application) -> laravel::Result<()> {
    let (story, _) = followed_story().await?;
    chapter(&story, 2, "The answer", in_days(3)).await?;
    chapter(&story, 3, "The storm", None).await?;
    let mail = mail::fake();

    announce_chapters().await?;

    mail.assert_nothing_sent();

    app.travel(4.days());
    announce_chapters().await?;

    mail.assert_queued_times::<NewChapters>(1);
    mail.assert_queued_where::<NewChapters>(|queued| queued.subject() == "New chapter of The Lighthouse: The answer");

    Ok(())
}

#[laravel::test]
async fn only_followers_with_a_verified_address_get_the_email(_app: Application) -> laravel::Result<()> {
    let (story, _) = followed_story().await?;
    let unverified = create!(User::factory().unverified() { email: "unverified@example.com" }).await?;
    unverified.followed_stories().attach(&story).await?;
    create!(User::factory() { email: "stranger@example.com" }).await?;
    let mut answer = chapter(&story, 2, "The answer", days_ago(0)).await?;
    let mail = mail::fake();

    announce_chapters().await?;

    mail.assert_queued_times::<NewChapters>(1);
    mail.assert_queued_where::<NewChapters>(|queued| queued.has_to("reader@example.com"));

    answer.refresh().await?;
    assert!(answer.announced_at.is_some());

    Ok(())
}
