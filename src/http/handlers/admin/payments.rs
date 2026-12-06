use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};

use crate::models::ReceivedLine;

/// Every payment on the site, newest first, for whichever writer it was.
pub async fn index() -> laravel::Result<Page> {
    let payments = ReceivedLine::all().simple_paginate::<ReceivedLine>(20).await?;

    head::merge(Head::new().title("All payments").paginated(&payments));

    Ok(inertia::render("admin/payments/Index", props! { payments }))
}
