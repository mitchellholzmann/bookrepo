use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::writing::stories;
use crate::models::{Chapter, Story, StoryPolicy, User};
use crate::support::rich_text;

#[laravel::input]
#[validate(authorize(StoryPolicy::update, route("story")))]
pub struct WriteChapter {
    #[validate(required, max_length(255))]
    title: String,
    #[validate(max_length(500000))]
    body: Option<String>,
}

pub async fn create(Authenticated(user): Authenticated<User>, story: Story) -> laravel::Result<Page> {
    user.authorize(StoryPolicy::update, &story).await?;

    head::merge(Head::new().title("New chapter"));

    Ok(inertia::render(
        "writing/chapters/Create",
        props! { story => json!({ "id": story.id, "title": story.title }) },
    ))
}

pub async fn store(story: Story, Valid(form): Valid<WriteChapter>) -> laravel::Result<Redirect> {
    create!(story.chapters() {
        position: story.next_chapter_position().await?,
        title: form.title,
        body: rich_text::clean(&form.body.unwrap_or_default()),
    })
    .await?;

    Ok(redirect!(stories::show, &story).with("status", "The chapter is added."))
}

pub async fn edit(Authenticated(user): Authenticated<User>, story: Story, chapter: Chapter) -> laravel::Result<Page> {
    user.authorize(StoryPolicy::update, &story).await?;

    head::merge(Head::new().title(&chapter.title));

    Ok(inertia::render(
        "writing/chapters/Edit",
        props! {
            story => json!({ "id": story.id, "title": story.title }),
            chapter => json!({ "id": chapter.id, "title": chapter.title, "body": chapter.body }),
        },
    ))
}

pub async fn update(story: Story, mut chapter: Chapter, Valid(form): Valid<WriteChapter>) -> laravel::Result<Redirect> {
    update!(chapter {
        title: form.title,
        body: rich_text::clean(&form.body.unwrap_or_default()),
    })
    .await?;

    Ok(redirect!(edit, &story, &chapter).with("status", "The chapter is saved."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    story: Story,
    chapter: Chapter,
) -> laravel::Result<Redirect> {
    user.authorize(StoryPolicy::update, &story).await?;

    chapter.delete().await?;

    Ok(redirect!(stories::show, &story).with("status", "The chapter is deleted."))
}
