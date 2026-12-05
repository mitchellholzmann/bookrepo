use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{PreventRequestForgery, Throttle};
use laravel::prelude::*;

use crate::http::handlers::{about, registrations, sessions, welcome};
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

    route.post("/logout", sessions::destroy).middleware(Authenticate);

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
