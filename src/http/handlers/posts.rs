use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use serde_json::json;

use crate::models::{Post, PostLine, PublishState};

pub async fn index() -> laravel::Result<Page> {
    let posts = PostLine::out().simple_paginate::<PostLine>(10).await?;

    head::merge(Head::new().title("Blog").paginated(&posts));

    Ok(inertia::render("posts/Index", props! { posts }))
}

pub async fn show(post: Post) -> laravel::Result<Page> {
    laravel::abort_if(post.publish_state() != PublishState::Published, 404)?;

    let writer = post.writer().first_or_fail().await?;

    head::merge(Head::new().title(&post.title));

    Ok(inertia::render(
        "posts/Show",
        props! {
            post => json!({
                "title": post.title,
                "body": post.body,
                "published_at": post.published_at,
            }),
            writer => json!({ "pen_name": writer.pen_name, "slug": writer.slug }),
        },
    ))
}
