use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::handlers::stories;
use crate::models::{Story, User};

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let mut cards = Vec::new();

    for story in user
        .followed_stories()
        .query()
        .scope(Story::is_public)
        .order_by(Story::title)
        .get()
        .await?
    {
        cards.push(stories::card(&story).await?);
    }

    head::merge(Head::new().title("Following"));

    Ok(inertia::render("following/Index", props! { stories => cards }))
}
