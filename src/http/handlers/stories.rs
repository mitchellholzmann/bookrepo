use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use serde_json::json;

use crate::models::Story;

pub mod chapters;

pub async fn show(story: Story) -> laravel::Result<Page> {
    let chapters = story.chapters_out().await?;

    laravel::abort_if(chapters.is_empty(), 404)?;

    let writer = story.writer().first_or_fail().await?;

    head::merge(Head::new().title(&story.title));

    Ok(inertia::render(
        "stories/Show",
        props! {
            story => json!({
                "title": story.title,
                "slug": story.slug,
                "synopsis": story.synopsis,
                "status": story.status,
                "cover_url": story.cover_url().await?,
            }),
            writer => json!({ "pen_name": writer.pen_name, "slug": writer.slug }),
            chapters,
        },
    ))
}
