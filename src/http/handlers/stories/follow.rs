use laravel::prelude::*;

use crate::http::handlers::stories;
use crate::models::{Chapter, Story, User};

pub async fn store(Authenticated(user): Authenticated<User>, story: Story) -> laravel::Result<Redirect> {
    laravel::abort_if(!story.chapters().filter(Chapter::is_out()).exists().await?, 404)?;

    if !user.follows(&story).await? {
        user.followed_stories().attach(&story).await?;
    }

    Ok(redirect!(stories::show, &story).with("status", format!("You now follow {}.", story.title)))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, story: Story) -> laravel::Result<Redirect> {
    user.followed_stories().detach(&story).await?;

    Ok(redirect!(stories::show, &story).with("status", format!("You no longer follow {}.", story.title)))
}
