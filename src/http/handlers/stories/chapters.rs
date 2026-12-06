use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Chapter, Story};

pub async fn show(story: Story, chapter: Chapter) -> laravel::Result<Page> {
    let chapters = story.chapters_out().await?;
    let index = chapters.iter().position(|line| line.id == chapter.id).or_abort(404)?;

    head::merge(Head::new().title(format!("{} · {}", chapter.title, story.title)));

    Ok(inertia::render(
        "stories/chapters/Show",
        props! {
            story => json!({ "title": story.title, "slug": story.slug }),
            chapter => json!({
                "number": index + 1,
                "title": chapter.title,
                "body": chapter.body,
            }),
            previous => index.checked_sub(1).and_then(|before| chapters.get(before)),
            next => chapters.get(index + 1),
        },
    ))
}
