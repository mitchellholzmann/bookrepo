use laravel::inertia::{self, Page, props};
use serde_json::json;

use crate::models::SiteSettings;

pub async fn show() -> laravel::Result<Page> {
    let writer = match SiteSettings::current().await?.primary_writer().first().await? {
        Some(writer) => Some(json!({
            "pen_name": writer.pen_name,
            "slug": writer.slug,
            "bio": writer.bio,
            "avatar_url": writer.avatar_url().await?,
        })),
        None => None,
    };

    Ok(inertia::render("Home", props! { writer => writer }))
}
