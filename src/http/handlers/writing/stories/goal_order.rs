use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::http::handlers::writing::stories::goals;
use crate::models::{Goal, Story, StoryPolicy};

const CHANGED: &str = "The goals of this story have changed, so the new order is not saved. Try again.";

#[laravel::input]
#[validate(authorize(StoryPolicy::update, route("story")))]
pub struct OrderGoals {
    #[validate(required, distinct)]
    goals: Vec<u64>,
}

/// Puts the goals of a story in a new order. A goal that readers gave to keeps its place.
pub async fn update(story: Story, Valid(form): Valid<OrderGoals>) -> laravel::Result<Redirect> {
    let current = story.goals().order_by(Goal::position).get().await?;
    let mut known: Vec<u64> = current.iter().map(|goal| goal.id).collect();
    let mut given = form.goals.clone();
    known.sort_unstable();
    given.sort_unstable();

    if known != given {
        return Err(refused(CHANGED));
    }

    for (goal, moved_here) in current.iter().zip(&form.goals) {
        if goal.id != *moved_here && goal.has_money().await? {
            return Err(refused(
                "Readers gave to one of these goals, so it keeps its place in the queue.",
            ));
        }
    }

    story.arrange_goals(&form.goals).await?;
    story.fill_goals().await?;

    Ok(redirect!(goals::index, &story))
}

fn refused(why: &str) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add("goals", why);

    errors.into()
}
