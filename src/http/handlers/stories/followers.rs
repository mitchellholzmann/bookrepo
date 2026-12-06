use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::home;
use crate::models::{Story, User};

// These pages are opened through the signed link in an email, so the follower does not have to log in.

pub async fn show(story: Story, follower: User) -> laravel::Result<Page> {
    head::merge(Head::new().title("Stop following"));

    Ok(inertia::render(
        "stories/followers/Show",
        props! {
            story => json!({ "title": story.title, "slug": story.slug }),
            following => follower.follows(&story).await?,
        },
    ))
}

pub async fn destroy(story: Story, follower: User) -> laravel::Result<Redirect> {
    follower.followed_stories().detach(&story).await?;

    Ok(redirect!(home::show).with("status", format!("You no longer follow {}.", story.title)))
}
