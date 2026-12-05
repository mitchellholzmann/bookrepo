use laravel::auth::{Auth, EmailVerification};
use laravel::hash::Password;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use spatie_honeypot::Honeypot;

use crate::http::handlers::email_verification;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct SignUp {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

pub async fn create(honeypot: Inject<Honeypot>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Sign up"));

    Ok(inertia::render(
        "auth/SignUp",
        props! { honeypot => honeypot.fields()? },
    ))
}

pub async fn store(
    auth: Auth<User>,
    verification: EmailVerification<User>,
    Valid(form): Valid<SignUp>,
) -> laravel::Result<Redirect> {
    let user = create!(User {
        name: &form.name,
        email: &form.email,
        password: &form.password,
    })
    .await?;

    auth.login(&user).await?;

    verification.send_link(&user).await?;

    Ok(redirect!(email_verification::show))
}
