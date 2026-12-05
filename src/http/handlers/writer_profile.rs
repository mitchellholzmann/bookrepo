use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde_json::json;

use crate::models::{User, Writer};

pub mod avatar;

#[laravel::input(fills = Writer)]
#[validate(authenticated)]
pub struct EditWriterProfile {
    #[validate(required, max_length(255))]
    pen_name: String,
    #[validate(max_length(2000))]
    bio: Option<String>,
}

pub async fn edit(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let writer = user.writer().first_or_fail().await?;

    head::merge(Head::new().title("Writer profile"));

    Ok(inertia::render(
        "writer-profile/Edit",
        props! {
            writer => json!({
                "pen_name": writer.pen_name,
                "slug": writer.slug,
                "bio": writer.bio,
                "avatar_url": writer.avatar_url().await?,
            }),
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<EditWriterProfile>,
) -> laravel::Result<Redirect> {
    let mut writer = user.writer().first_or_fail().await?;

    update!(writer { ..form }).await?;

    Ok(redirect!(edit).with("status", "Your writer profile is saved."))
}
