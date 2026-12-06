use laravel::prelude::*;

use crate::models::{Book, Story, StoryPolicy, User};

/// The book as readers get it, for the writer to look at.
pub async fn show(Authenticated(user): Authenticated<User>, story: Story, book: Book) -> laravel::Result<Response> {
    user.authorize(StoryPolicy::update, &story).await?;

    book.download().await
}
