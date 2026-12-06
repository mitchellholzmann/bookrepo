use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::writing::stories::goals;
use crate::models::{Chapter, Goal, Story, StoryPolicy};

#[laravel::input]
#[validate(authorize(StoryPolicy::update, route("story")))]
pub struct LinkChapter {
    /// Empty to take the chapter off the goal.
    chapter: Option<u64>,
}

/// Says which chapter of the story came from a goal that readers brought together.
pub async fn update(story: Story, mut goal: Goal, Valid(form): Valid<LinkChapter>) -> laravel::Result<Redirect> {
    if goal.funded_at.is_none() {
        invalid!(chapter => "Readers have not brought this goal together yet.");
    }

    if goal.cancelled_at.is_some() {
        invalid!(chapter => "This goal is cancelled.");
    }

    if let Some(chapter) = form.chapter {
        if !story.chapters().filter(Chapter::id.eq(chapter)).exists().await? {
            invalid!(chapter => "Pick one of the chapters of this story.");
        }

        if Goal::query()
            .filter(Goal::chapter_id.eq(chapter))
            .filter(Goal::id.ne(goal.id))
            .exists()
            .await?
        {
            invalid!(chapter => "This chapter already belongs to another goal.");
        }
    }

    update!(goal {
        chapter_id: form.chapter
    })
    .await?;

    let status = match form.chapter {
        Some(_) => "The chapter of the goal is saved.",
        None => "The goal has no chapter now.",
    };

    Ok(redirect!(goals::index, &story).with("status", status))
}
