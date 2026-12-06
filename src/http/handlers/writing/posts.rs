use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

use crate::models::{Post, PostPolicy, PublishState, User};
use crate::support::rich_text;

#[laravel::input]
#[validate(authenticated)]
pub struct NewPost {
    #[validate(required, max_length(255))]
    title: String,
    #[validate(max_length(500000))]
    body: Option<String>,
    #[serde(default)]
    state: PublishState,
    #[validate(required_if(state, "scheduled"), label = "time")]
    publish_at: Option<Timestamp>,
}

#[laravel::input]
#[validate(authorize(PostPolicy::update, route("post")))]
pub struct EditPost {
    #[validate(required, max_length(255))]
    title: String,
    #[validate(max_length(500000))]
    body: Option<String>,
    #[serde(default)]
    state: PublishState,
    #[validate(required_if(state, "scheduled"), label = "time")]
    publish_at: Option<Timestamp>,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let writer = user.writer().first_or_fail().await?;
    let posts = writer.posts().order_by(Post::id.desc()).get().await?;

    head::merge(Head::new().title("Blog"));

    Ok(inertia::render(
        "writing/posts/Index",
        props! {
            posts => posts
                .iter()
                .map(|post| {
                    json!({
                        "id": post.id,
                        "title": post.title,
                        "state": post.publish_state(),
                        "published_at": post.published_at,
                    })
                })
                .collect::<Vec<_>>(),
        },
    ))
}

pub async fn create() -> Page {
    head::merge(Head::new().title("New post"));

    inertia::render("writing/posts/Create", props! {})
}

pub async fn store(Authenticated(user): Authenticated<User>, Valid(form): Valid<NewPost>) -> laravel::Result<Redirect> {
    let writer = user.writer().first_or_fail().await?;
    let published_at = form.state.moment(form.publish_at, None)?;

    create!(writer.posts() {
        title: form.title,
        body: rich_text::clean(&form.body.unwrap_or_default()),
        published_at: published_at,
    })
    .await?;

    Ok(redirect!(index).with("status", "Your post is created."))
}

pub async fn edit(Authenticated(user): Authenticated<User>, post: Post) -> laravel::Result<Page> {
    user.authorize(PostPolicy::update, &post).await?;

    head::merge(Head::new().title(&post.title));

    Ok(inertia::render(
        "writing/posts/Edit",
        props! {
            post => json!({
                "id": post.id,
                "title": post.title,
                "body": post.body,
                "state": post.publish_state(),
                "published_at": post.published_at,
            }),
        },
    ))
}

pub async fn update(mut post: Post, Valid(form): Valid<EditPost>) -> laravel::Result<Redirect> {
    let published_at = form.state.moment(form.publish_at, post.published_at)?;

    update!(post {
        title: form.title,
        body: rich_text::clean(&form.body.unwrap_or_default()),
        published_at: published_at,
    })
    .await?;

    Ok(redirect!(edit, &post).with("status", "Your post is saved."))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, post: Post) -> laravel::Result<Redirect> {
    user.authorize(PostPolicy::delete, &post).await?;

    post.delete().await?;

    Ok(redirect!(index).with("status", "Your post is deleted."))
}
