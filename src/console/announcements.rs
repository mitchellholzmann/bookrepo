use laravel::db::{self, col};
use laravel::mail;
use laravel::model::update;
use laravel::stream::TryStreamExt;

use crate::mail::NewChapters;
use crate::models::{Chapter, ChapterLine, Story, User};

/// Email the followers of each story about its chapters that have come out since the last time.
///
/// Nothing runs at the moment a scheduled chapter comes out, so this looks for such chapters
/// every minute. Chapters of one story that come out together go in one email.
pub async fn announce_chapters() -> laravel::Result<()> {
    let stories = Story::query()
        .has_where(Story::chapters, Chapter::is_out() & Chapter::announced_at.is_null())
        .get()
        .await?;

    for story in stories {
        announce(&story).await?;
    }

    Ok(())
}

async fn announce(story: &Story) -> laravel::Result<()> {
    db::transaction(async |_| {
        // The lock keeps a second run from sending the same email while this one is busy.
        let chapters: Vec<ChapterLine> = db::table("chapters")
            .select(["id", "title", "published_at"])
            .filter(
                col("story_id").eq(story.id)
                    & col("published_at").le(laravel::now().timestamp())
                    & col("announced_at").is_null(),
            )
            .order_by("position")
            .lock_for_update()
            .get()
            .await?;

        if chapters.is_empty() {
            return Ok(());
        }

        let ids = chapters.iter().map(|chapter| chapter.id);
        update!(story.chapters().filter(Chapter::id.is_in(ids)) { announced_at: laravel::now().timestamp() }).await?;

        let writer = story.writer().first_or_fail().await?;
        let mut followers = story
            .followers()
            .query()
            .filter(User::email_verified_at.is_not_null())
            .chunk_by_id(100);

        while let Some(followers) = followers.try_next().await? {
            for follower in followers {
                mail::to(&follower)
                    .queue(NewChapters::new(story, &writer, &chapters, &follower)?)
                    .await?;
            }
        }

        Ok(())
    })
    .await
}
