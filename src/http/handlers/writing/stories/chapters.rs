use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;
use serde_json::json;

use crate::http::handlers::writing::stories;
use crate::models::{Chapter, PublishState, Story, StoryPolicy, User};
use crate::support::rich_text;

#[laravel::input]
#[validate(authorize(StoryPolicy::update, route("story")))]
pub struct WriteChapter {
    #[validate(required, max_length(255))]
    title: String,
    #[validate(max_length(500000))]
    body: Option<String>,
    #[serde(default)]
    state: PublishState,
    #[validate(required_if(state, "scheduled"), label = "time")]
    publish_at: Option<Timestamp>,
}

impl WriteChapter {
    /// A chapter that is already out keeps the moment it came out.
    fn published_at(&self, current: Option<Timestamp>) -> laravel::Result<Option<Timestamp>> {
        match (self.state, self.publish_at) {
            (PublishState::Draft, _) => Ok(None),
            (PublishState::Published, _) => Ok(current
                .filter(Dates::is_past)
                .or_else(|| Some(laravel::now().timestamp()))),
            (PublishState::Scheduled, Some(at)) if at.is_future() => Ok(Some(at)),
            (PublishState::Scheduled, _) => {
                let mut errors = InvalidInput::new();
                errors.add("publish_at", "Pick a time that is still to come.");

                Err(errors.into())
            }
        }
    }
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
    let published_at = form.published_at(None)?;

    create!(story.chapters() {
        position: story.next_chapter_position().await?,
        title: form.title,
        body: rich_text::clean(&form.body.unwrap_or_default()),
        published_at: published_at,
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
            chapter => json!({
                "id": chapter.id,
                "title": chapter.title,
                "body": chapter.body,
                "state": chapter.publish_state(),
                "published_at": chapter.published_at,
            }),
        },
    ))
}

pub async fn update(story: Story, mut chapter: Chapter, Valid(form): Valid<WriteChapter>) -> laravel::Result<Redirect> {
    let published_at = form.published_at(chapter.published_at)?;

    update!(chapter {
        title: form.title,
        body: rich_text::clean(&form.body.unwrap_or_default()),
        published_at: published_at,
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
