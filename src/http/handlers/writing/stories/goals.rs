use laravel::config::Section;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::config::payments::Payments;
use crate::models::{Chapter, Contribution, Goal, Story, StoryPolicy, User};
use crate::support::money;

#[laravel::input]
#[validate(authorize(StoryPolicy::update, route("story")))]
pub struct WriteGoal {
    #[validate(required, max_length(100))]
    title: String,
    #[validate(max_length(1000))]
    description: Option<String>,
    #[validate(required)]
    target: String,
    minimum: Option<String>,
}

impl WriteGoal {
    /// The target and the least a reader can put in at once, both in cents.
    /// Without a minimum it is the lowest amount the site takes.
    fn amounts(&self) -> laravel::Result<(u32, u32)> {
        let Some(target) = money::cents(&self.target).filter(|target| Goal::TARGETS.contains(target)) else {
            invalid!(target => "Give an amount between 1.00 and 99,999.99, such as 50 or 75.50.");
        };
        let minimum = match self.minimum.as_deref() {
            Some(minimum) => money::price(minimum).filter(|minimum| *minimum <= target),
            None => Some(*money::PRICES.start()),
        };
        let Some(minimum) = minimum else {
            invalid!(minimum => "Give an amount from 1.00 up to the amount of the goal, such as 5 or 2.50.");
        };

        Ok((target, minimum))
    }
}

/// The goals of a story in the order of their queue.
pub async fn index(Authenticated(user): Authenticated<User>, story: Story) -> laravel::Result<Page> {
    user.authorize(StoryPolicy::update, &story).await?;

    let mut goals = Vec::new();

    for goal in story.goals().order_by(Goal::position).get().await? {
        let chapter = goal.chapter().first().await?;

        goals.push(json!({
            "id": goal.id,
            "title": goal.title,
            "description": goal.description,
            "target": goal.target,
            "minimum": goal.minimum,
            "currency": goal.currency,
            "collected": goal.collected().await?,
            "in_points": goal.collected_in_points().await?,
            "funded_at": goal.funded_at,
            "has_money": goal.has_money().await?,
            "cancelled_at": goal.cancelled_at,
            "to_give_back": goal.shares().count().await?,
            "chapter": chapter.map(|chapter| json!({
                "title": chapter.title,
                "state": chapter.publish_state(),
            })),
        }));
    }

    head::merge(Head::new().title(format!("Chapter goals · {}", story.title)));

    Ok(inertia::render(
        "writing/goals/Index",
        props! {
            story => json!({ "id": story.id, "title": story.title }),
            goals,
            waiting => Contribution::waiting_for(&story).await?,
        },
    ))
}

pub async fn create(
    Authenticated(user): Authenticated<User>,
    payments: Section<Payments>,
    story: Story,
) -> laravel::Result<Page> {
    user.authorize(StoryPolicy::update, &story).await?;

    head::merge(Head::new().title("New chapter goal"));

    Ok(inertia::render(
        "writing/goals/Create",
        props! {
            story => json!({ "id": story.id, "title": story.title }),
            currency => payments.currency(),
        },
    ))
}

/// A new goal goes to the end of the queue.
pub async fn store(
    payments: Section<Payments>,
    story: Story,
    Valid(form): Valid<WriteGoal>,
) -> laravel::Result<Redirect> {
    let (target, minimum) = form.amounts()?;

    create!(story.goals() {
        position: story.next_goal_position().await?,
        title: form.title,
        description: form.description,
        target: target,
        minimum: minimum,
        currency: payments.currency(),
    })
    .await?;

    // Money that came in above the last goal has waited for this one.
    story.fill_goals().await?;

    Ok(redirect!(index, &story).with("status", "The goal is added."))
}

pub async fn edit(Authenticated(user): Authenticated<User>, story: Story, goal: Goal) -> laravel::Result<Page> {
    user.authorize(StoryPolicy::update, &story).await?;

    // The chapter of a goal is picked once readers brought the goal together.
    // A chapter that came from another goal is not offered.
    let chapters = match goal.funded_at.filter(|_| goal.cancelled_at.is_none()) {
        Some(_) => Some(
            story
                .chapters()
                .doesnt_have_where(Chapter::goal, Goal::id.ne(goal.id))
                .order_by(Chapter::position)
                .get()
                .await?
                .into_iter()
                .map(|chapter| json!({ "id": chapter.id, "title": chapter.title }))
                .collect::<Vec<_>>(),
        ),
        None => None,
    };

    head::merge(Head::new().title(&goal.title));

    Ok(inertia::render(
        "writing/goals/Edit",
        props! {
            story => json!({ "id": story.id, "title": story.title }),
            goal => json!({
                "id": goal.id,
                "title": goal.title,
                "description": goal.description,
                "target": goal.target,
                "minimum": goal.minimum,
                "currency": goal.currency,
                "has_money": goal.has_money().await?,
                "chapter_id": goal.chapter_id,
                "can_be_cancelled": goal.can_be_cancelled().await?,
                "cancelled_at": goal.cancelled_at,
                "to_give_back": goal.shares().count().await?,
            }),
            chapters,
        },
    ))
}

pub async fn update(story: Story, mut goal: Goal, Valid(form): Valid<WriteGoal>) -> laravel::Result<Redirect> {
    let (target, minimum) = form.amounts()?;

    if target != goal.target && goal.has_money().await? {
        invalid!(target => "Readers gave to this goal, so its amount stays as it is.");
    }

    update!(goal {
        title: form.title,
        description: form.description,
        target: target,
        minimum: minimum,
    })
    .await?;

    Ok(redirect!(index, &story).with("status", "The goal is saved."))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, story: Story, goal: Goal) -> laravel::Result<Redirect> {
    user.authorize(StoryPolicy::update, &story).await?;

    if goal.has_money().await? {
        invalid!(goal => "Readers gave to this goal, so it cannot be deleted.");
    }

    goal.delete().await?;
    story.fill_goals().await?;

    Ok(redirect!(index, &story).with("status", "The goal is deleted."))
}
