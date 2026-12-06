use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{DonationLine, User};

/// The donations a writer received, newest first, each with the message the giver left.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let writer = user.writer().first_or_fail().await?;
    let donations = DonationLine::of(&writer).simple_paginate::<DonationLine>(20).await?;

    head::merge(Head::new().title("Donations").paginated(&donations));

    Ok(inertia::render("writing/donations/Index", props! { donations }))
}
