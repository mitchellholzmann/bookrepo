use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{PreventRequestForgery, Throttle};
use laravel::prelude::*;

use crate::http::handlers::{about, email_verification, registrations, sessions, welcome};
use crate::http::middleware::protect_against_spam;

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route.get("/about", about::show);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/sign-up", registrations::create);
        route
            .post("/sign-up", registrations::store)
            .middleware(Throttle::per_minute(6).bucket("sign-up"))
            .middleware(protect_against_spam);

        route.get("/login", sessions::create);
        route.post("/login", sessions::store);
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", sessions::destroy);

        route.get("/verify-email", email_verification::show);
        route
            .post("/verify-email", email_verification::store)
            .middleware(Throttle::per_minute(6).bucket("verification-send"));
        route
            .get("/verify-email/{id}/{hash}", email_verification::update)
            .middleware(Throttle::per_minute(6).bucket("verification-verify"));
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
