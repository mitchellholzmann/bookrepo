use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::http::handlers::writing::stories;
use crate::models::{Chapter, Story, StoryPolicy};

#[laravel::input]
#[validate(authorize(StoryPolicy::update, route("story")))]
pub struct OrderChapters {
    #[validate(required, distinct)]
    chapters: Vec<u64>,
}

pub async fn update(story: Story, Valid(form): Valid<OrderChapters>) -> laravel::Result<Redirect> {
    let mut current = story.chapters().pluck(Chapter::id).await?;
    let mut given = form.chapters.clone();
    current.sort_unstable();
    given.sort_unstable();

    if current != given {
        let mut errors = InvalidInput::new();
        errors.add(
            "chapters",
            "The chapters of this story have changed, so the new order is not saved. Try again.",
        );

        return Err(errors.into());
    }

    story.arrange_chapters(&form.chapters).await?;

    Ok(redirect!(stories::show, &story))
}
