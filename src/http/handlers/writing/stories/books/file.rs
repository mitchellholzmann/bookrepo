use laravel::container::Inject;
use laravel::http::UploadedFile;
use laravel::prelude::*;
use spatie_medialibrary::MediaLibrary;

use crate::http::handlers::writing::stories::books;
use crate::models::{Book, Story, StoryPolicy, User};

#[laravel::input]
#[validate(authorize(StoryPolicy::update, route("story")))]
pub struct UploadFile {
    #[validate(required, mimes("application/epub+zip"), max_kilobytes(10240))]
    file: UploadedFile,
}

/// The book as readers get it, for the writer to look at.
pub async fn show(Authenticated(user): Authenticated<User>, story: Story, book: Book) -> laravel::Result<Response> {
    user.authorize(StoryPolicy::update, &story).await?;

    book.download().await
}

/// A file the writer made themselves takes the place of the one made from the chapters.
pub async fn store(
    story: Story,
    book: Book,
    library: Inject<MediaLibrary>,
    Valid(form): Valid<UploadFile>,
) -> laravel::Result<Redirect> {
    library
        .add_media_from_upload(&book.media_owner()?, &form.file)?
        .using_file_name("book.epub")
        .to_media_collection(Book::FILES, None)
        .await?;

    Ok(redirect!(books::edit, &story, &book).with("status", "Your file is saved. Readers get it from now on."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    story: Story,
    book: Book,
    library: Inject<MediaLibrary>,
) -> laravel::Result<Redirect> {
    user.authorize(StoryPolicy::update, &story).await?;

    library
        .clear_media_collection(&book.media_owner()?, Book::FILES)
        .await?;

    Ok(redirect!(books::edit, &story, &book).with(
        "status",
        "Your file is removed. Readers get a file made from the chapters again.",
    ))
}
