use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use serde_json::json;

use crate::http::handlers::stories;
use crate::models::Writer;

pub async fn show(writer: Writer) -> laravel::Result<Page> {
    head::merge(Head::new().title(&writer.pen_name));

    Ok(inertia::render(
        "writers/Show",
        props! {
            writer => json!({
                "pen_name": writer.pen_name,
                "bio": writer.bio,
                "avatar_url": writer.avatar_url().await?,
            }),
            stories => stories::cards(&writer).await?,
        },
    ))
}
