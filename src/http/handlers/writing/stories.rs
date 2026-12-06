use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::models::{Chapter, Story, StoryPolicy, StoryStatus, User};

pub mod books;
pub mod chapter_order;
pub mod chapters;
pub mod cover;
pub mod goal_cancellation;
pub mod goal_chapter;
pub mod goal_order;
pub mod goals;
pub mod release;

#[laravel::input(fills = Story)]
#[validate(authenticated)]
pub struct NewStory {
    #[validate(required, max_length(255))]
    title: String,
    #[validate(max_length(2000))]
    synopsis: Option<String>,
}

#[laravel::input(fills = Story)]
#[validate(authorize(StoryPolicy::update, route("story")))]
pub struct EditStory {
    #[validate(required, max_length(255))]
    title: String,
    #[validate(max_length(2000))]
    synopsis: Option<String>,
    status: StoryStatus,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let writer = user.writer().first_or_fail().await?;
    let mut stories = Vec::new();

    for story in writer.stories().order_by(Story::id.desc()).get().await? {
        stories.push(json!({
            "id": story.id,
            "title": story.title,
            "status": story.status,
            "cover_url": story.cover_url().await?,
        }));
    }

    head::merge(Head::new().title("Stories"));

    Ok(inertia::render("writing/stories/Index", props! { stories }))
}

pub async fn create() -> Page {
    head::merge(Head::new().title("New story"));

    inertia::render("writing/stories/Create", props! {})
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<NewStory>,
) -> laravel::Result<Redirect> {
    let writer = user.writer().first_or_fail().await?;

    let story = create!(writer.stories() { ..form }).await?;

    Ok(redirect!(show, &story).with("status", "Your story is created."))
}

pub async fn show(Authenticated(user): Authenticated<User>, story: Story) -> laravel::Result<Page> {
    user.authorize(StoryPolicy::update, &story).await?;

    let chapters = story
        .chapters()
        .with(Chapter::minimum_tier)
        .order_by(Chapter::position)
        .get()
        .await?;

    head::merge(Head::new().title(&story.title));

    Ok(inertia::render(
        "writing/stories/Show",
        props! {
            story => json!({
                "id": story.id,
                "title": story.title,
                "status": story.status,
                "cover_url": story.cover_url().await?,
            }),
            chapters => chapters
                .iter()
                .map(|chapter| {
                    json!({
                        "id": chapter.id,
                        "title": chapter.title,
                        "state": chapter.publish_state(),
                        "published_at": chapter.published_at,
                        "access": chapter.access(),
                        "minimum_tier": chapter.minimum_tier.as_ref().map(|tier| &tier.name),
                    })
                })
                .collect::<Vec<_>>(),
        },
    ))
}

pub async fn edit(Authenticated(user): Authenticated<User>, story: Story) -> laravel::Result<Page> {
    user.authorize(StoryPolicy::update, &story).await?;

    head::merge(Head::new().title(&story.title));

    Ok(inertia::render(
        "writing/stories/Edit",
        props! {
            story => json!({
                "id": story.id,
                "title": story.title,
                "synopsis": story.synopsis,
                "status": story.status,
                "cover_url": story.cover_url().await?,
            }),
            bought => story.is_bought().await?,
            given_to => story.has_contributions().await?,
        },
    ))
}

pub async fn update(mut story: Story, Valid(form): Valid<EditStory>) -> laravel::Result<Redirect> {
    update!(story { ..form }).await?;

    Ok(redirect!(edit, &story).with("status", "Your story is saved."))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, story: Story) -> laravel::Result<Redirect> {
    user.authorize(StoryPolicy::delete, &story).await?;

    // Readers who paid to read it for good would lose it.
    if story.is_bought().await? {
        invalid!(story => "This story cannot be deleted, because readers have bought it, chapters of it or a book of it.");
    }
    if story.has_contributions().await? {
        invalid!(story => "This story cannot be deleted, because readers gave to its chapter goals.");
    }

    story.delete().await?;

    Ok(redirect!(index).with("status", "Your story is deleted."))
}
