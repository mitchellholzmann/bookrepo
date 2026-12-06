use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Story, User};

#[laravel::input(fills = Story)]
#[validate(authenticated)]
pub struct NewStory {
    #[validate(required, max_length(255))]
    title: String,
    #[validate(max_length(2000))]
    synopsis: Option<String>,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let writer = user.writer().first_or_fail().await?;
    let stories = writer.stories().order_by(Story::id.desc()).get().await?;

    head::merge(Head::new().title("Stories"));

    Ok(inertia::render(
        "writing/stories/Index",
        props! {
            stories => stories
                .iter()
                .map(|story| json!({ "id": story.id, "title": story.title, "status": story.status }))
                .collect::<Vec<_>>(),
        },
    ))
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

    create!(writer.stories() { ..form }).await?;

    Ok(redirect!(index).with("status", "Your story is created."))
}
