use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::http::handlers::writing::stories;
use crate::models::{ReleaseMode, Story, StoryPolicy, User};

#[laravel::input]
#[validate(authorize(StoryPolicy::update, route("story")))]
pub struct EditRelease {
    mode: ReleaseMode,
    #[validate(max_value(3650))]
    public_wait: Option<u32>,
    #[serde(default)]
    #[validate(max_items(100))]
    tiers: Vec<EditTierWait>,
}

#[laravel::input]
pub struct EditTierWait {
    #[validate(required)]
    id: u64,
    #[validate(max_value(3650))]
    wait: Option<u32>,
}

pub async fn edit(Authenticated(user): Authenticated<User>, story: Story) -> laravel::Result<Page> {
    user.authorize(StoryPolicy::update, &story).await?;

    let tiers = story.tier_waits().await?;

    head::merge(Head::new().title(format!("Early access · {}", story.title)));

    Ok(inertia::render(
        "writing/stories/release/Edit",
        props! {
            story => json!({
                "id": story.id,
                "title": story.title,
                "mode": story.release_mode,
                "public_wait": story.public_wait,
            }),
            tiers => tiers
                .iter()
                .map(|tier| json!({ "id": tier.id, "name": tier.name, "wait": tier.wait }))
                .collect::<Vec<_>>(),
        },
    ))
}

pub async fn update(mut story: Story, Valid(form): Valid<EditRelease>) -> laravel::Result<Redirect> {
    if form.mode == ReleaseMode::Open {
        update!(story {
            release_mode: form.mode
        })
        .await?;

        return Ok(saved(&story));
    }

    let public_wait = form.public_wait.unwrap_or(0);
    let mut longest = public_wait;
    let mut waits = Vec::new();

    // The tiers of the writer from the lowest to the highest, each with the wait the form gives it.
    for tier in story.tier_waits().await? {
        let Some(index) = form.tiers.iter().position(|given| given.id == tier.id) else {
            continue;
        };
        let wait = form.tiers[index].wait.unwrap_or(0);

        if wait > longest {
            invalid!(format!("tiers.{index}.wait") => "A tier cannot wait longer than a lower tier or than readers without a tier.");
        }

        longest = wait;
        waits.push((tier.id, wait));
    }

    update!(story {
        release_mode: form.mode,
        public_wait: public_wait
    })
    .await?;
    story.set_tier_waits(&waits).await?;

    Ok(saved(&story))
}

fn saved(story: &Story) -> Redirect {
    redirect!(stories::show, story).with("status", "The early access of your story is saved.")
}
