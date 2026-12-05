use laravel::auth::{EmailVerification, InvalidVerificationLink, MustVerifyEmail};
use laravel::head::{self, Head};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::url::InvalidSignature;

use crate::http::handlers::welcome;
use crate::models::User;

#[laravel::auth::page(verification_notice)]
pub async fn show(user: Authenticated<User>) -> Response {
    if user.has_verified_email() {
        return Redirect::intended(welcome::show, ()).into_response();
    }

    head::merge(Head::new().title("Verify your email address"));

    inertia::render("auth/VerifyEmail", props! { email => &user.email }).into_response()
}

pub async fn store(user: Authenticated<User>, verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    if user.has_verified_email() {
        return Ok(Redirect::intended(welcome::show, ()));
    }

    verification.send_link(&user).await?;

    Ok(Redirect::back().with("status", "We have sent you a new verification link."))
}

#[laravel::auth::page(verify_email)]
pub async fn update(verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    if let Err(error) = verification.verify().await {
        if error.is::<InvalidSignature>() || error.is::<InvalidVerificationLink>() {
            return Ok(redirect!(show).with(
                "status",
                "That verification link has expired or is not valid. Please request a new one.",
            ));
        }

        return Err(error);
    }

    Ok(Redirect::intended(welcome::show, ()).with("status", "Your email address is verified."))
}
