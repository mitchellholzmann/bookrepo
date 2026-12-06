use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{PaymentLine, User};

pub mod receipt;
pub mod refund;

/// What a reader has paid, newest first.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let payments = PaymentLine::of(&user).simple_paginate::<PaymentLine>(20).await?;

    head::merge(Head::new().title("Your payments").paginated(&payments));

    Ok(inertia::render("payments/Index", props! { payments }))
}
