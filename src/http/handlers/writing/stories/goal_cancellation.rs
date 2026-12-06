use laravel::config::Section;
use laravel::head::{self, Head};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::config::services::Stripe;
use crate::http::handlers::writing::stories::goals;
use crate::models::{Goal, Share, Story, StoryPolicy, User};

/// Asks whether a goal should really be cancelled, and says what goes back to readers.
pub async fn create(Authenticated(user): Authenticated<User>, story: Story, goal: Goal) -> laravel::Result<Response> {
    user.authorize(StoryPolicy::update, &story).await?;

    if !goal.can_be_cancelled().await? {
        return Ok(redirect!(goals::index, &story)
            .with("status", "That goal cannot be cancelled.")
            .into_response());
    }

    let in_points = goal.collected_in_points().await?;
    let with_points = goal.contributions_with_points().await?;

    head::merge(Head::new().title(format!("Cancel {}", goal.title)));

    Ok(inertia::render(
        "writing/goals/cancellation/Create",
        props! {
            story => json!({ "id": story.id, "title": story.title }),
            goal => json!({
                "id": goal.id,
                "title": goal.title,
                "currency": goal.currency,
                "reached": goal.funded_at.is_some(),
            }),
            // What was paid with money goes back as money, and points go back as points.
            contributions => goal.shares().count().await?.saturating_sub(with_points),
            amount => goal.collected().await?.saturating_sub(in_points),
            points => in_points / Share::CENTS_PER_POINT,
        },
    )
    .into_response())
}

/// Cancels a goal and gives back what readers gave for it. For a goal that is cancelled already,
/// it tries once more to give back what is still there.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    config: Section<Stripe>,
    story: Story,
    mut goal: Goal,
) -> laravel::Result<Redirect> {
    user.authorize(StoryPolicy::update, &story).await?;

    if !config.is_set() {
        invalid!(goal => "The site takes no payments at the moment, so nothing can be given back.");
    }

    if goal.cancelled_at.is_none() && !goal.can_be_cancelled().await? {
        invalid!(goal => "This goal cannot be cancelled.");
    }

    goal.cancel().await?;

    Ok(redirect!(goals::index, &story).with(
        "status",
        "The goal is cancelled. The readers who gave get back what they gave, and an email about it.",
    ))
}
