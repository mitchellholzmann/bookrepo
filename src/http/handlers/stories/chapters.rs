use laravel::auth::Auth;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Chapter, Story, User};
use crate::support::rich_text;

pub async fn show(auth: Auth<User>, story: Story, chapter: Chapter) -> laravel::Result<Page> {
    let reader = auth.user().await?;
    let chapters = story.chapters_for(reader.as_ref()).await?;
    let index = chapters
        .iter()
        .position(|listed| listed.line.id == chapter.id)
        .or_abort(404)?;
    let previous = index.checked_sub(1).and_then(|before| chapters.get(before));
    let next = chapters.get(index + 1);

    head::merge(Head::new().title(format!("{} · {}", chapter.title, story.title)));

    let Some(lock) = chapters[index].lock else {
        return Ok(inertia::render(
            "stories/chapters/Show",
            props! {
                story => json!({ "title": story.title, "slug": story.slug }),
                chapter => json!({
                    "number": index + 1,
                    "title": chapter.title,
                    "body": chapter.body,
                }),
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
        .find(|tier| {
            story
                .release_mode
                .lock(
                    tier.wait.unwrap_or(story.public_wait),
                    chapter.published_at,
                    chapters.len() - index,
                )
                .is_none()
        })
        .map(|tier| tier.name);

    // The text of a locked chapter never leaves the server, only its first words.
    Ok(inertia::render(
        "stories/chapters/Locked",
        props! {
            story => json!({ "title": story.title, "slug": story.slug }),
            chapter => json!({
                "number": index + 1,
                "title": chapter.title,
                "preview": rich_text::preview(&chapter.body),
            }),
            lock,
            open_to,
            previous,
            next,
        },
    ))
}
