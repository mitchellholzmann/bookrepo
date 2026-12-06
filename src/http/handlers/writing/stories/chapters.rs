use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::writing::stories;
use crate::models::{Story, StoryPolicy, User};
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
