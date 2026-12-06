use laravel::auth::Auth;
use laravel::config::Section;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use serde_json::{Value, json};

use crate::config::payments::Payments;
use crate::config::services::Stripe;
use crate::models::{PointEntry, Purchase, Story, User, Writer};

pub mod books;
pub mod chapters;
pub mod contributions;
pub mod follow;
pub mod followers;
pub mod points;
pub mod purchase;

/// The stories of a writer that readers can open, newest first, as shown in a list on a public page.
pub async fn cards(writer: &Writer) -> laravel::Result<Vec<Value>> {
    let mut cards = Vec::new();

    for story in writer
        .stories()
        .scope(Story::is_public)
        .order_by(Story::id.desc())
        .get()
        .await?
    {
        cards.push(card(&story).await?);
    }

    Ok(cards)
}

/// A story as shown in a list on a public page.
pub async fn card(story: &Story) -> laravel::Result<Value> {
    Ok(json!({
        "title": story.title,
        "slug": story.slug,
        "synopsis": story.synopsis,
        "status": story.status,
        "cover_url": story.cover_url().await?,
    }))
}

pub async fn show(
    auth: Auth<User>,
    config: Section<Stripe>,
    payments: Section<Payments>,
    story: Story,
) -> laravel::Result<Page> {
    let reader = auth.user().await?;
    let chapters = story.chapters_for(reader.as_ref()).await?;

    laravel::abort_if(chapters.is_empty(), 404)?;

    let writer = story.writer().first_or_fail().await?;
    let following = match &reader {
        Some(user) => Some(user.follows(&story).await?),
        None => None,
    };

    let bought = match &reader {
        Some(user) => Purchase::of(user, &story).await?.story,
        None => false,
    };
    let price = story.price_of_story().filter(|_| config.is_set() && !bought);
    // The goal readers can give to now.
    let goal = match story.collecting_goal().await? {
        Some(goal) if config.is_set() => Some(json!({
            "title": goal.title,
            "description": goal.description,
            "target": goal.target,
            "collected": goal.collected().await?,
            "currency": goal.currency,
        })),
        _ => None,
    };

    // The points the reader can put into that goal.
    let points = match &reader {
        Some(user) if goal.is_some() => PointEntry::balance(user.id, story.writer_id).await?,
        _ => 0,
    };

    head::merge(Head::new().title(&story.title));

    Ok(inertia::render(
        "stories/Show",
        props! {
            story => json!({
                "title": story.title,
                "slug": story.slug,
                "synopsis": story.synopsis,
                "status": story.status,
                "cover_url": story.cover_url().await?,
            }),
            writer => json!({ "pen_name": writer.pen_name, "slug": writer.slug }),
            chapters,
            following,
            bought,
            offer => price.map(|price| json!({ "price": price, "currency": payments.currency() })),
            goal,
            points,
            awaited_goals => story.awaited_goals().await?,
            books => books::cards_for(&story, &config, &payments).await?,
        },
    ))
}
