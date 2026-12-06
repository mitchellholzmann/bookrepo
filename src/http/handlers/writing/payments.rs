use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{ReceivedLine, User};

/// Everything readers paid a writer, newest first: months of memberships, donations and what was bought.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let writer = user.writer().first_or_fail().await?;
    let payments = ReceivedLine::of(&writer).simple_paginate::<ReceivedLine>(20).await?;

    head::merge(Head::new().title("Payments").paginated(&payments));

    Ok(inertia::render("writing/payments/Index", props! { payments }))
}
