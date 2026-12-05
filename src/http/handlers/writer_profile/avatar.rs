use laravel::container::Inject;
use laravel::http::UploadedFile;
use laravel::prelude::*;
use spatie_medialibrary::MediaLibrary;

use crate::http::handlers::writer_profile;
use crate::models::{User, Writer};

#[laravel::input]
#[validate(authenticated)]
pub struct UploadAvatar {
    #[validate(required, mimes("image/jpeg", "image/png"), max_kilobytes(4096))]
    avatar: UploadedFile,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    library: Inject<MediaLibrary>,
    Valid(form): Valid<UploadAvatar>,
) -> laravel::Result<Redirect> {
    let writer = user.writer().first_or_fail().await?;
    let extension = form.avatar.extension().unwrap_or("jpg");

    library
        .add_media_from_upload(&writer.media_owner()?, &form.avatar)?
        .using_file_name(format!("avatar.{extension}"))
        .to_media_collection(Writer::AVATARS, None)
        .await?;

    Ok(redirect!(writer_profile::edit).with("status", "Your avatar is saved."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    library: Inject<MediaLibrary>,
) -> laravel::Result<Redirect> {
    let writer = user.writer().first_or_fail().await?;

    library
        .clear_media_collection(&writer.media_owner()?, Writer::AVATARS)
        .await?;

    Ok(redirect!(writer_profile::edit).with("status", "Your avatar is removed."))
}
