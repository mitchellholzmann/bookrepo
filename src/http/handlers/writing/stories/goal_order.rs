use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::http::handlers::writing::stories::goals;
use crate::models::{Goal, Story, StoryPolicy};

#[laravel::input]
#[validate(authorize(StoryPolicy::update, route("story")))]
pub struct OrderGoals {
    #[validate(required, distinct)]
    goals: Vec<u64>,
}

pub async fn update(story: Story, Valid(form): Valid<OrderGoals>) -> laravel::Result<Redirect> {
    let mut current = story.goals().pluck(Goal::id).await?;
    let mut given = form.goals.clone();
    current.sort_unstable();
    given.sort_unstable();

    if current != given {
        let mut errors = InvalidInput::new();
        errors.add(
            "goals",
            "The goals of this story have changed, so the new order is not saved. Try again.",
        );

        return Err(errors.into());
    }

    story.arrange_goals(&form.goals).await?;

    Ok(redirect!(goals::index, &story))
}
