use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::mail;
use laravel::time::Timestamp;

use crate::mail::NewChapters;
use crate::models::{Audience, Purchase, Story, User};

#[derive(db::FromRow)]
struct Follower {
    user_id: u64,
    notified_at: Timestamp,
}

#[derive(db::FromRow)]
struct TierHolder {
    user_id: u64,
    tier_id: u64,
}

/// Email the followers of each story about the chapters that have opened to them since the last time.
///
/// Nothing runs at the moment a chapter comes out or opens to more readers, so this looks for
/// such chapters every minute. Chapters of one story that open together go in one email.
pub async fn announce_chapters() -> laravel::Result<()> {
    for story in Story::query().has(Story::followers).get().await? {
        announce(&story).await?;
    }

    Ok(())
}

async fn announce(story: &Story) -> laravel::Result<()> {
    // The database keeps moments in whole seconds, so a chapter that is saved later in this
    // second can get a moment that has already passed. Looking only at what opened before this
    // second leaves such a chapter for the next run instead of skipping it for good.
    let until = Timestamp::from_second(laravel::now().timestamp().as_second() - 1)?;
    let chapters = story.chapters_out().await?;

    let opened = |audience: Audience| -> Vec<Option<Timestamp>> {
        story
            .release_mode
            .openings(audience, &chapters)
            .into_iter()
            .map(|opening| opening.filter(|opening| *opening <= until))
            .collect()
    };
    let to_everyone = opened(story.everyone());
    let to_tiers: HashMap<u64, Vec<Option<Timestamp>>> = story
        .tier_waits()
        .await?
        .into_iter()
        .map(|tier| (tier.id, opened(tier.audience())))
        .collect();

    // Someone who bought the whole story reads a chapter as soon as it is out,
    // unless the chapter is kept for a tier.
    let to_buyers = opened(Audience::Readers { wait: 0, level: 0 });
    // Someone who has a book reads a chapter in it as soon as it is out, also one that is kept for a tier.
    let in_a_book = opened(Audience::Everything);

    let Some(latest) = to_tiers
        .values()
        .chain([&to_everyone, &to_buyers, &in_a_book])
        .flatten()
        .flatten()
        .max()
        .copied()
    else {
        return Ok(());
    };

    db::transaction(async |_| {
        // The lock keeps a second run from sending the same email while this one is busy.
        let followers: Vec<Follower> = db::table("follows")
            .select(["user_id", "notified_at"])
            .filter(col("story_id").eq(story.id) & col("notified_at").lt(latest))
            .lock_for_update()
            .get()
            .await?;

        if followers.is_empty() {
            return Ok(());
        }

        db::table("follows")
            .filter(col("story_id").eq(story.id) & col("notified_at").lt(latest))
            .update(db::values! { notified_at: until })
            .await?;

        let writer = story.writer().first_or_fail().await?;
        let tiers = story.tiers_of_readers().await?;

        for followers in followers.chunks(100) {
            let bought = Purchase::of_readers(followers.iter().map(|follower| follower.user_id), story).await?;
            let users = User::query()
                .filter(User::id.is_in(followers.iter().map(|follower| follower.user_id)))
                .filter(User::email_verified_at.is_not_null())
                .get()
                .await?;

            for user in users {
                let Some(follower) = followers.iter().find(|follower| follower.user_id == user.id) else {
                    continue;
                };
                let openings = tiers
                    .get(&user.id)
                    .and_then(|tier| to_tiers.get(tier))
                    .unwrap_or(&to_everyone);
                let bought = bought.get(&user.id);
                let mut new = Vec::new();

                for (index, chapter) in chapters.iter().enumerate() {
                    let mut opening = openings[index];

                    if let Some(bought) = bought {
                        // A chapter the reader bought by itself was theirs before it opened to them.
                        if bought.chapters.contains(&chapter.id) {
                            continue;
                        }
                        if bought.story {
                            opening = sooner(opening, to_buyers[index]);
                        }
                        if bought.has_in_a_book(chapter.id) {
                            opening = sooner(opening, in_a_book[index]);
                        }
                    }

                    if opening.is_some_and(|opening| opening > follower.notified_at) {
                        new.push(chapter.clone());
                    }
                }

                if !new.is_empty() {
                    mail::to(&user)
                        .queue(NewChapters::new(story, &writer, &new, &user)?)
                        .await?;
                }
            }
        }

        Ok(())
    })
    .await
}

/// The earlier of two moments at which a chapter opened, when it opened at all.
fn sooner(one: Option<Timestamp>, other: Option<Timestamp>) -> Option<Timestamp> {
    match (one, other) {
        (Some(one), Some(other)) => Some(one.min(other)),
        (one, other) => one.or(other),
    }
}

impl Story {
    /// The highest tier each reader has with the writer of this story at the moment.
    async fn tiers_of_readers(&self) -> laravel::Result<HashMap<u64, u64>> {
        let now = laravel::now().timestamp();
        let holders: Vec<TierHolder> = db::table("access_grants")
            .join("tiers", col("tiers.id").eq(col("access_grants.tier_id")))
            .select(["access_grants.user_id", "access_grants.tier_id"])
            .filter(col("tiers.writer_id").eq(self.writer_id))
            .filter(col("access_grants.ends_at").is_null() | col("access_grants.ends_at").gt(now))
            .order_by("tiers.level")
            .get()
            .await?;

        // A later row is a higher tier and replaces a lower one of the same reader.
        Ok(holders
            .into_iter()
            .map(|holder| (holder.user_id, holder.tier_id))
            .collect())
    }
}
