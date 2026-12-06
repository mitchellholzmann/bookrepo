use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::json;

use crate::http::handlers::writing::{stories, tiers};
use crate::models::{Chapter, ChapterAccess, PublishState, Story, StoryPolicy, Tier, User};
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
    #[serde(default)]
    access: ChapterAccess,
    #[validate(required_if(access, "tier"), label = "tier")]
    minimum_tier_id: Option<u64>,
}

impl WriteChapter {
    /// The tier the chapter is kept for, which must be one of the writer of the story.
    async fn minimum_tier(&self, story: &Story) -> laravel::Result<Option<u64>> {
        let (ChapterAccess::Tier, Some(id)) = (self.access, self.minimum_tier_id) else {
            return Ok(None);
        };

        if !Tier::is_offered_by(id, story.writer_id).await? {
            invalid!(minimum_tier_id => "Pick one of your tiers.");
        }

        Ok(Some(id))
    }
}

pub async fn create(Authenticated(user): Authenticated<User>, story: Story) -> laravel::Result<Page> {
    user.authorize(StoryPolicy::update, &story).await?;

    head::merge(Head::new().title("New chapter"));

    Ok(inertia::render(
        "writing/chapters/Create",
        props! {
            story => json!({ "id": story.id, "title": story.title }),
            tiers => tiers::options(story.writer_id).await?,
        },
    ))
}

pub async fn store(story: Story, Valid(form): Valid<WriteChapter>) -> laravel::Result<Redirect> {
    let published_at = form.state.moment(form.publish_at, None)?;
    let minimum_tier = form.minimum_tier(&story).await?;

    create!(story.chapters() {
        position: story.next_chapter_position().await?,
        title: form.title,
        body: rich_text::clean(&form.body.unwrap_or_default()),
        published_at: published_at,
        always_open: form.access == ChapterAccess::Open,
        minimum_tier_id: minimum_tier,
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
                "access": chapter.access(),
                "minimum_tier_id": chapter.minimum_tier_id,
            }),
            tiers => tiers::options(story.writer_id).await?,
            bought => chapter.is_bought().await?,
            marks_a_book => chapter.marks_a_book().await?,
        },
    ))
}

pub async fn update(story: Story, mut chapter: Chapter, Valid(form): Valid<WriteChapter>) -> laravel::Result<Redirect> {
    let published_at = form.state.moment(form.publish_at, chapter.published_at)?;
    let minimum_tier = form.minimum_tier(&story).await?;

    update!(chapter {
        title: form.title,
        body: rich_text::clean(&form.body.unwrap_or_default()),
        published_at: published_at,
        always_open: form.access == ChapterAccess::Open,
        minimum_tier_id: minimum_tier,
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

    // Readers who paid to read it for good would lose it.
    if chapter.is_bought().await? {
        invalid!(chapter => "This chapter cannot be deleted, because readers have bought it.");
    }
    // The book would begin or end somewhere else, and cover chapters it was not made for.
    if chapter.marks_a_book().await? {
        invalid!(chapter => "This chapter cannot be deleted, because a book begins or ends with it.");
    }

    chapter.delete().await?;

    Ok(redirect!(stories::show, &story).with("status", "The chapter is deleted."))
}
