use laravel::container::Inject;
use laravel::http::UploadedFile;
use laravel::prelude::*;
use spatie_medialibrary::MediaLibrary;

use crate::http::handlers::writing::stories;
use crate::models::{Story, StoryPolicy, User};

#[laravel::input]
#[validate(authorize(StoryPolicy::update, route("story")))]
pub struct UploadCover {
    #[validate(required, mimes("image/jpeg", "image/png"), max_kilobytes(4096))]
    cover: UploadedFile,
}

pub async fn store(
    story: Story,
    library: Inject<MediaLibrary>,
    Valid(form): Valid<UploadCover>,
) -> laravel::Result<Redirect> {
    let extension = form.cover.extension().unwrap_or("jpg");

    library
        .add_media_from_upload(&story.media_owner()?, &form.cover)?
        .using_file_name(format!("cover.{extension}"))
        .to_media_collection(Story::COVERS, None)
        .await?;

    Ok(redirect!(stories::edit, &story).with("status", "The cover is saved."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    story: Story,
    library: Inject<MediaLibrary>,
) -> laravel::Result<Redirect> {
    user.authorize(StoryPolicy::update, &story).await?;

    library
        .clear_media_collection(&story.media_owner()?, Story::COVERS)
        .await?;

    Ok(redirect!(stories::edit, &story).with("status", "The cover is removed."))
}
