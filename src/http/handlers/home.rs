use laravel::inertia::{self, Page, props};
use serde_json::json;

use crate::http::handlers::{posts, stories};
use crate::models::SiteSettings;

pub async fn show() -> laravel::Result<Page> {
    let Some(writer) = SiteSettings::current().await?.primary_writer().first().await? else {
        return Ok(inertia::render(
            "Home",
            props! { writer => None::<()>, stories => Vec::<()>::new(), posts => Vec::<()>::new() },
        ));
    };

    Ok(inertia::render(
        "Home",
        props! {
            writer => json!({
                "pen_name": writer.pen_name,
                "slug": writer.slug,
                "bio": writer.bio,
                "avatar_url": writer.avatar_url().await?,
            }),
            stories => stories::cards(&writer).await?,
            posts => posts::latest(&writer).await?,
        },
    ))
}
