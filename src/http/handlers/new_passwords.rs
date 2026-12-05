use laravel::auth::Passwords;
use laravel::hash::Password;
use laravel::head::{self, Head};
use laravel::inertia::{self, props};
use laravel::prelude::*;

use crate::http::handlers::{password_reset_links, sessions};
use crate::models::User;

#[laravel::query]
pub struct ResetLink {
    #[default]
    email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ResetPassword {
    #[validate(required)]
    token: String,
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

#[laravel::auth::page(reset_password)]
pub async fn create(
    passwords: Passwords<User>,
    Params(token): Params<String>,
    Query(ResetLink { email }): Query<ResetLink>,
) -> laravel::Result<Response> {
    if passwords.validate(&email, &token).await?.is_none() {
        return Ok(redirect!(password_reset_links::create)
            .with(
                "status",
                "That link has expired or was already used. Please request a new one.",
            )
            .into_response());
    }

    head::merge(Head::new().title("Choose a new password"));

    Ok(inertia::render("auth/ResetPassword", props! { token => token, email => email }).into_response())
}

pub async fn store(passwords: Passwords<User>, Valid(form): Valid<ResetPassword>) -> laravel::Result<Redirect> {
    passwords.reset(&form.email, &form.token, &form.password).await?;

    Ok(redirect!(sessions::create).with("status", "Your password has been changed. You can log in with it now."))
}
