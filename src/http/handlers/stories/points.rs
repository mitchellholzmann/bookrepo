use laravel::config::Section;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::config::services::Stripe;
use crate::http::handlers::stories::{self, contributions};
use crate::models::{Contribution, PointEntry, Story, User};

#[laravel::input]
#[validate(authenticated)]
pub struct GivePoints {
    #[validate(required, min_value(1))]
    points: u32,
    /// A reader is named by their account, unless they ask not to be.
    #[serde(default)]
    anonymous: bool,
}

/// The form where a reader chooses how many of their points go into the goal that collects.
pub async fn create(
    Authenticated(reader): Authenticated<User>,
    config: Section<Stripe>,
    story: Story,
) -> laravel::Result<Page> {
    let goal = contributions::collecting_goal(&config, &story).await?;
    let balance = PointEntry::balance(reader.id, story.writer_id).await?;
    let room = goal.room_for_points().await?;
    let writer = story.writer().first_or_fail().await?;

    head::merge(Head::new().title(format!("Use your points · {}", story.title)));

    Ok(inertia::render(
        "stories/points/Create",
        props! {
            story => json!({ "title": story.title, "slug": story.slug }),
            writer => writer.pen_name,
            goal => json!({
                "title": goal.title,
                "description": goal.description,
                "target": goal.target,
                "collected": goal.collected().await?,
                "currency": goal.currency,
            }),
            // What the reader has with the writer of the story, and how many of those fit in the goal.
            balance,
            most => balance.min(room),
            name => reader.name,
        },
    ))
}

/// Puts points of the reader into the goal that collects. One point fills 1.00 of it.
pub async fn store(
    Authenticated(reader): Authenticated<User>,
    config: Section<Stripe>,
    story: Story,
    Valid(form): Valid<GivePoints>,
) -> laravel::Result<Redirect> {
    let goal = contributions::collecting_goal(&config, &story).await?;
    let balance = PointEntry::balance(reader.id, story.writer_id).await?;
    let room = goal.room_for_points().await?;

    if form.points > balance {
        invalid!(points => match balance {
            0 => "You have no points to use for this story.".to_string(),
            1 => "You have 1 point to use for this story.".to_string(),
            balance => format!("You have {balance} points to use for this story."),
        });
    }
    if form.points > room {
        invalid!(points => match room {
            0 => "Less than 1.00 is left to fill in this goal, so no point fits in it.".to_string(),
            1 => "Only 1 point fits in what is left of this goal.".to_string(),
            room => format!("Only {room} points fit in what is left of this goal."),
        });
    }

    let name = (!form.anonymous).then_some(reader.name.as_str());

    if Contribution::give_points(&story, &reader, form.points, name)
        .await?
        .is_none()
    {
        invalid!(points => "Your points or the goal changed in the meantime. Look at what is left and try again.");
    }

    let given = match form.points {
        1 => "Your point counts".to_string(),
        points => format!("Your {points} points count"),
    };

    Ok(redirect!(stories::show, &story).with(
        "status",
        format!("Thank you! {given} for the chapter goal {}.", goal.title),
    ))
}
