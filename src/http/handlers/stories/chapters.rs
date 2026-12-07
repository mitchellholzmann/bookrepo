use laravel::auth::Auth;
use laravel::config::Section;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::config::payments::Payments;
use crate::config::services::Stripe;
use crate::http::handlers::stories::books;
use crate::http::handlers::tiers;
use crate::models::{Chapter, Story, User};
use crate::support::rich_text;

pub mod purchase;

pub async fn show(
    auth: Auth<User>,
    config: Section<Stripe>,
    payments: Section<Payments>,
    story: Story,
    chapter: Chapter,
) -> laravel::Result<Page> {
    let reader = auth.user().await?;
    let chapters = story.chapters_out().await?;
    let index = chapters.iter().position(|line| line.id == chapter.id).or_abort(404)?;
    let previous = index.checked_sub(1).and_then(|before| chapters.get(before));
    let next = chapters.get(index + 1);

    let lock = story.locks_for(reader.as_ref(), &chapters).await?.swap_remove(index);

    head::merge(Head::new().title(format!("{} · {}", chapter.title, story.title)));

    let Some(lock) = lock else {
        // A chapter that came from a goal thanks the readers who brought it together.
        let credits = match chapter.goal().first().await? {
            Some(goal) => Some(goal.credits().await?),
            None => None,
        };

        return Ok(inertia::render(
            "stories/chapters/Show",
            props! {
                story => json!({ "title": story.title, "slug": story.slug }),
                chapter => json!({
                    "number": index + 1,
                    "title": chapter.title,
                    "body": chapter.body,
                }),
                credits,
                previous,
                next,
            },
        ));
    };

    // The lowest tier that can open the chapter now.
    let open_to = story
        .tier_waits()
        .await?
        .into_iter()
        .find(|tier| story.release_mode.locks(tier.audience(), &chapters)[index].is_none());
    let tier_offer = match &open_to {
        Some(tier) => tiers::offer(&config, reader.as_ref(), story.writer_id, tier.level).await?,
        None => None,
    };
    // A chapter that only waits can be bought, by itself or with the whole story.
    let sold = config.is_set() && lock.is_for_sale();

    // The text of a locked chapter never leaves the server, only its first words.
    Ok(inertia::render(
        "stories/chapters/Locked",
        props! {
            story => json!({ "title": story.title, "slug": story.slug }),
            chapter => json!({
                "id": chapter.id,
                "number": index + 1,
                "title": chapter.title,
                "preview": rich_text::preview(&chapter.body),
            }),
            lock,
            open_to => open_to.map(|tier| tier.name),
            tier_offer,
            offers => json!({
                "chapter": story.price_of_chapter().filter(|_| sold),
                "story": story.price_of_story().filter(|_| sold),
                "books": books::offers_with(&story, &chapter, &config).await?,
                "currency": payments.currency(),
            }),
            previous,
            next,
        },
    ))
}
