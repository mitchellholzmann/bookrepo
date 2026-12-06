use laravel::auth::Auth;
use laravel::config::Section;
use laravel::db::col;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use serde_json::json;

use crate::config::services::Stripe;
use crate::http::handlers::tiers;
use crate::models::{Post, PostLine, PublishState, User, Writer};
use crate::support::rich_text;

/// The newest posts of a writer that readers can open, as shown on the home page.
pub async fn latest(writer: &Writer) -> laravel::Result<Vec<PostLine>> {
    PostLine::out()
        .filter(col("posts.writer_id").eq(writer.id))
        .limit(3)
        .get()
        .await
}

pub async fn index() -> laravel::Result<Page> {
    let posts = PostLine::out().simple_paginate::<PostLine>(10).await?;

    head::merge(Head::new().title("Blog").paginated(&posts));

    Ok(inertia::render("posts/Index", props! { posts }))
}

pub async fn show(auth: Auth<User>, stripe: Section<Stripe>, post: Post) -> laravel::Result<Page> {
    laravel::abort_if(post.publish_state() != PublishState::Published, 404)?;

    let writer = post.writer().first_or_fail().await?;
    let reader = auth.user().await?;

    head::merge(Head::new().title(&post.title));

    // The text of a post the reader cannot open never leaves the server, only its first words.
    if let Some(tier) = post.tier_missed_by(reader.as_ref()).await? {
        return Ok(inertia::render(
            "posts/Locked",
            props! {
                post => json!({
                    "title": post.title,
                    "preview": rich_text::preview(&post.body),
                    "published_at": post.published_at,
                }),
                writer => json!({ "pen_name": writer.pen_name, "slug": writer.slug }),
                tier_offer => tiers::offer(&stripe, reader.as_ref(), writer.id, tier.level).await?,
                tier => tier.name,
            },
        ));
    }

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
