use app::console::announce_chapters;
use app::mail::NewChapters;
use app::models::{AccessGrant, Book, Chapter, Purchase, ReleaseMode, Story, Tier, User, Writer};
use laravel::db;
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn days_ago(days: i64) -> Option<Timestamp> {
    Some(laravel::now().minus(days.days()).timestamp())
}

fn an_hour_ago() -> Option<Timestamp> {
    Some(laravel::now().minus(1.hour()).timestamp())
}

fn in_days(days: i64) -> Option<Timestamp> {
    Some(laravel::now().plus(days.days()).timestamp())
}

/// A reader who follows the story since yesterday.
async fn follower(story: &Story, email: &str) -> laravel::Result<User> {
    let follower = create!(User::factory() { email: email }).await?;
    follower
        .followed_stories()
        .attach((story, db::values! { notified_at: days_ago(1) }))
        .await?;

    Ok(follower)
}

/// A story with a chapter that came out a week ago, and a reader who follows it since yesterday.
async fn followed_story() -> laravel::Result<(Story, User)> {
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let story = create!(Story::factory() { writer: &writer, title: "The Lighthouse" }).await?;
    chapter(&story, 1, "The letter", days_ago(7)).await?;

    let follower = follower(&story, "reader@example.com").await?;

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
    let answer = chapter(&story, 2, "The answer", an_hour_ago()).await?;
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

    announce_chapters().await?;

    mail.assert_queued_times::<NewChapters>(1);

    Ok(())
}

#[laravel::test]
async fn chapters_that_come_out_together_go_in_one_email(_app: Application) -> laravel::Result<()> {
    let (story, _) = followed_story().await?;
    chapter(&story, 3, "The storm", an_hour_ago()).await?;
    chapter(&story, 2, "The answer", an_hour_ago()).await?;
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
    unverified
        .followed_stories()
        .attach((&story, db::values! { notified_at: days_ago(1) }))
        .await?;
    create!(User::factory() { email: "stranger@example.com" }).await?;
    chapter(&story, 2, "The answer", an_hour_ago()).await?;
    let mail = mail::fake();

    announce_chapters().await?;

    mail.assert_queued_times::<NewChapters>(1);
    mail.assert_queued_where::<NewChapters>(|queued| queued.has_to("reader@example.com"));

    Ok(())
}

#[laravel::test]
async fn a_new_follower_hears_nothing_about_chapters_that_were_already_out(_app: Application) -> laravel::Result<()> {
    let (story, _) = followed_story().await?;
    chapter(&story, 2, "The answer", days_ago(2)).await?;
    let late = create!(User::factory() { email: "late@example.com" }).await?;
    late.followed_stories().attach(&story).await?;
    let mail = mail::fake();

    announce_chapters().await?;

    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_follower_hears_about_a_chapter_when_it_opens_to_them(app: Application) -> laravel::Result<()> {
    let (mut story, _) = followed_story().await?;
    let writer = story.writer().first_or_fail().await?;
    update!(story {
        release_mode: ReleaseMode::ByDays,
        public_wait: 3u32
    })
    .await?;
    let patron_tier = create!(Tier::factory() { writer: &writer }).await?;
    story.set_tier_waits(&[(patron_tier.id, 0)]).await?;
    let patron = follower(&story, "patron@example.com").await?;
    create!(AccessGrant::factory() { user: &patron, tier: &patron_tier }).await?;
    chapter(&story, 2, "The answer", an_hour_ago()).await?;
    let mail = mail::fake();

    announce_chapters().await?;

    mail.assert_queued_times::<NewChapters>(1);
    mail.assert_queued_where::<NewChapters>(|queued| queued.has_to("patron@example.com"));

    app.travel(2.days());
    announce_chapters().await?;

    mail.assert_queued_times::<NewChapters>(1);

    app.travel(2.days());
    announce_chapters().await?;

    mail.assert_queued_times::<NewChapters>(2);
    mail.assert_queued_where::<NewChapters>(|queued| {
        queued.has_to("reader@example.com") && queued.subject() == "New chapter of The Lighthouse: The answer"
    });

    Ok(())
}

#[laravel::test]
async fn a_new_chapter_tells_followers_about_the_older_chapter_it_opens(_app: Application) -> laravel::Result<()> {
    let (mut story, _) = followed_story().await?;
    let writer = story.writer().first_or_fail().await?;
    update!(story {
        release_mode: ReleaseMode::ByChapters,
        public_wait: 1u32
    })
    .await?;
    let patron_tier = create!(Tier::factory() { writer: &writer }).await?;
    story.set_tier_waits(&[(patron_tier.id, 0)]).await?;
    let patron = follower(&story, "patron@example.com").await?;
    create!(AccessGrant::factory() { user: &patron, tier: &patron_tier }).await?;
    chapter(&story, 2, "The answer", an_hour_ago()).await?;
    let mail = mail::fake();

    announce_chapters().await?;

    mail.assert_queued_times::<NewChapters>(2);
    mail.assert_queued_where::<NewChapters>(|queued| {
        queued.has_to("patron@example.com") && queued.subject() == "New chapter of The Lighthouse: The answer"
    });
    mail.assert_queued_where::<NewChapters>(|queued| {
        queued.has_to("reader@example.com") && queued.subject() == "New chapter of The Lighthouse: The letter"
    });

    Ok(())
}

#[laravel::test]
async fn only_followers_with_the_tier_hear_about_a_chapter_that_is_kept_for_it(
    _app: Application,
) -> laravel::Result<()> {
    let (story, _) = followed_story().await?;
    let writer = story.writer().first_or_fail().await?;
    let patron_tier = create!(Tier::factory() { writer: &writer }).await?;
    let patron = follower(&story, "patron@example.com").await?;
    create!(AccessGrant::factory() { user: &patron, tier: &patron_tier }).await?;
    create!(Chapter::factory() {
        story: &story,
        position: 2,
        title: "The bonus",
        published_at: an_hour_ago(),
        minimum_tier_id: Some(patron_tier.id),
    })
    .await?;
    let mail = mail::fake();

    announce_chapters().await?;

    mail.assert_queued_times::<NewChapters>(1);
    mail.assert_queued_where::<NewChapters>(|queued| {
        queued.has_to("patron@example.com") && queued.subject() == "New chapter of The Lighthouse: The bonus"
    });

    Ok(())
}

#[laravel::test]
async fn a_follower_who_bought_the_story_hears_about_a_chapter_as_soon_as_it_is_out(
    app: Application,
) -> laravel::Result<()> {
    let (mut story, _) = followed_story().await?;
    let writer = story.writer().first_or_fail().await?;
    update!(story {
        release_mode: ReleaseMode::ByDays,
        public_wait: 3u32
    })
    .await?;
    let patron_tier = create!(Tier::factory() { writer: &writer }).await?;
    let answer = chapter(&story, 2, "The answer", an_hour_ago()).await?;
    create!(Chapter::factory() {
        story: &story,
        position: 3,
        title: "The bonus",
        published_at: an_hour_ago(),
        minimum_tier_id: Some(patron_tier.id),
    })
    .await?;
    let of_the_story = follower(&story, "story@example.com").await?;
    create!(Purchase::factory() { user: &of_the_story, story: &story }).await?;
    let of_the_chapter = follower(&story, "chapter@example.com").await?;
    create!(Purchase::factory() {
        user: &of_the_chapter,
        story: &story,
        chapter_id: Some(answer.id),
    })
    .await?;
    let mail = mail::fake();

    announce_chapters().await?;

    mail.assert_queued_times::<NewChapters>(1);
    mail.assert_queued_where::<NewChapters>(|queued| {
        queued.has_to("story@example.com") && queued.subject() == "New chapter of The Lighthouse: The answer"
    });

    app.travel(4.days());
    announce_chapters().await?;

    mail.assert_queued_times::<NewChapters>(2);
    mail.assert_queued_where::<NewChapters>(|queued| queued.has_to("reader@example.com"));

    Ok(())
}

#[laravel::test]
async fn a_follower_with_a_book_hears_about_the_chapters_in_it_as_soon_as_they_are_out(
    app: Application,
) -> laravel::Result<()> {
    let (mut story, _) = followed_story().await?;
    let writer = story.writer().first_or_fail().await?;
    update!(story {
        release_mode: ReleaseMode::ByDays,
        public_wait: 3u32
    })
    .await?;
    let patron_tier = create!(Tier::factory() { writer: &writer }).await?;
    let answer = chapter(&story, 2, "The answer", an_hour_ago()).await?;
    let bonus = create!(Chapter::factory() {
        story: &story,
        position: 3,
        title: "The bonus",
        published_at: an_hour_ago(),
        minimum_tier_id: Some(patron_tier.id),
    })
    .await?;
    chapter(&story, 4, "The reply", an_hour_ago()).await?;
    let book = create!(Book::factory() {
        story: &story,
        first_chapter_id: Some(answer.id),
        last_chapter_id: Some(bonus.id),
    })
    .await?;
    let with_the_book = follower(&story, "book@example.com").await?;
    create!(Purchase::factory() { user: &with_the_book, story: &story, book_id: Some(book.id) }).await?;
    let mail = mail::fake();

    announce_chapters().await?;

    // The book has the chapter that is kept for a tier too.
    mail.assert_queued_times::<NewChapters>(1);
    mail.assert_queued_where::<NewChapters>(|queued| {
        queued.has_to("book@example.com") && queued.subject() == "2 new chapters of The Lighthouse"
    });

    app.travel(4.days());
    announce_chapters().await?;

    mail.assert_queued_times::<NewChapters>(3);
    mail.assert_queued_where::<NewChapters>(|queued| {
        queued.has_to("book@example.com") && queued.subject() == "New chapter of The Lighthouse: The reply"
    });
    mail.assert_queued_where::<NewChapters>(|queued| {
        queued.has_to("reader@example.com") && queued.subject() == "2 new chapters of The Lighthouse"
    });

    Ok(())
}
