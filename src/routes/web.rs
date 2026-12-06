use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{PreventRequestForgery, Throttle, ValidateSignature};
use laravel::prelude::*;
use laravel::routing::resource;
use spatie_permission::{MiddlewareKind, PermissionMiddleware, PermissionRegistrar};

use crate::http::handlers::{
    about, admin, books, email_verification, following, home, memberships, new_passwords, password_reset_links,
    payment_method, payments, points, posts, receipts, registrations, sessions, stories, support, tiers,
    writer_profile, writers,
};
use crate::http::middleware::protect_against_spam;
use crate::models::{Role, User};

pub fn routes(route: &mut Router) {
    route.get("/", home::show);
    route.get("/about", about::show);
    route.get("/writers/{writer:slug}", writers::show);
    route.get("/writers/{writer:slug}/donations/create", writers::donations::create);
    route
        .post("/writers/{writer:slug}/donations", writers::donations::store)
        .middleware(Throttle::per_minute(6).bucket("donation"));
    route.get("/writers/{writer:slug}/donations/{checkout}", writers::donations::show);
    route.get("/blog", posts::index);
    route.get("/blog/{post:slug}", posts::show);
    route.get("/stories/{story:slug}", stories::show);
    route.get(
        "/stories/{story:slug}/contributions/create",
        stories::contributions::create,
    );
    route
        .post("/stories/{story:slug}/contributions", stories::contributions::store)
        .middleware(Throttle::per_minute(6).bucket("contribution"));
    route.get(
        "/stories/{story:slug}/contributions/{checkout}",
        stories::contributions::show,
    );
    route
        .get("/stories/{story:slug}/chapters/{chapter}", stories::chapters::show)
        .scope_bindings();
    route
        .get("/stories/{story:slug}/books/{book}", stories::books::show)
        .scope_bindings();
    route
        .get("/stories/{story:slug}/followers/{user}", stories::followers::show)
        .middleware(ValidateSignature);
    route
        .delete("/stories/{story:slug}/followers/{user}", stories::followers::destroy)
        .middleware(ValidateSignature);
    route
        .get("/receipts/{payment}", receipts::show)
        .middleware(ValidateSignature);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/sign-up", registrations::create);
        route
            .post("/sign-up", registrations::store)
            .middleware(Throttle::per_minute(6).bucket("sign-up"))
            .middleware(protect_against_spam);

        route.get("/login", sessions::create);
        route.post("/login", sessions::store);

        route.get("/forgot-password", password_reset_links::create);
        route
            .post("/forgot-password", password_reset_links::store)
            .middleware(Throttle::per_minute(6).bucket("password-reset-link"));

        route.get("/reset-password/{token}", new_passwords::create);
        route
            .post("/reset-password", new_passwords::store)
            .middleware(Throttle::per_minute(6).bucket("password-reset"));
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

        route.get("/following", following::index);
        route.get("/books", books::index);
        route.post("/stories/{story:slug}/follow", stories::follow::store);
        route.delete("/stories/{story:slug}/follow", stories::follow::destroy);

        route.get("/stories/{story:slug}/points/create", stories::points::create);
        route.post("/stories/{story:slug}/points", stories::points::store);

        route.get("/stories/{story:slug}/purchase/create", stories::purchase::create);
        route.get("/stories/{story:slug}/purchase", stories::purchase::show);
        route
            .get(
                "/stories/{story:slug}/chapters/{chapter}/purchase/create",
                stories::chapters::purchase::create,
            )
            .scope_bindings();
        route
            .get(
                "/stories/{story:slug}/chapters/{chapter}/purchase",
                stories::chapters::purchase::show,
            )
            .scope_bindings();

        route
            .get("/stories/{story:slug}/books/{book}/file", stories::books::file::show)
            .scope_bindings();
        route
            .get(
                "/stories/{story:slug}/books/{book}/purchase/create",
                stories::books::purchase::create,
            )
            .scope_bindings();
        route
            .get(
                "/stories/{story:slug}/books/{book}/purchase",
                stories::books::purchase::show,
            )
            .scope_bindings();

        route.get("/tiers/{tier}/membership/create", tiers::membership::create);
        route.get("/tiers/{tier}/membership", tiers::membership::show);
        route.get("/support", support::index);
        route.post(
            "/memberships/{membership}/cancellation",
            memberships::cancellation::store,
        );
        route.delete(
            "/memberships/{membership}/cancellation",
            memberships::cancellation::destroy,
        );
        route.get("/memberships/{membership}/tier/edit", memberships::tier::edit);
        route.put("/memberships/{membership}/tier", memberships::tier::update);
        route.get("/payment-method/edit", payment_method::edit);
        route.get("/payment-method", payment_method::show);
        route.get("/payments", payments::index);
        route.get("/points", points::index);
        route.get("/payments/{payment}/receipt", payments::receipt::show);
        route.get("/payments/{payment}/refund/create", payments::refund::create);
        route.post("/payments/{payment}/refund", payments::refund::store);

        route.middleware(only(Role::Admin)).prefix("/admin").group(|route| {
            route.get("/payments", admin::payments::index);
        });

        route.middleware(only(Role::Writer)).group(|route| {
            resource!(writer_profile).single();
            route.post("/writer-profile/avatar", writer_profile::avatar::store);
            route.delete("/writer-profile/avatar", writer_profile::avatar::destroy);

            route.prefix("/writing").group(|route| {
                use crate::http::handlers::writing::{donations, payments, posts, stories, supporters, tiers};

                resource!(stories);
                resource!(posts);
                resource!(tiers);
                route.get("/supporters", supporters::index);
                route.get("/supporters/create", supporters::create);
                route.post("/supporters", supporters::store);
                route.delete("/supporters/{access_grant}", supporters::destroy);
                route.get("/donations", donations::index);
                route.get("/payments", payments::index);
                resource!(stories::chapters).scope_bindings();
                resource!(stories::chapter_order).single();
                resource!(stories::goals).scope_bindings();
                resource!(stories::goal_order).single();
                route
                    .put("/stories/{story}/goals/{goal}/chapter", stories::goal_chapter::update)
                    .scope_bindings();
                route
                    .get(
                        "/stories/{story}/goals/{goal}/cancellation/create",
                        stories::goal_cancellation::create,
                    )
                    .scope_bindings();
                route
                    .post(
                        "/stories/{story}/goals/{goal}/cancellation",
                        stories::goal_cancellation::store,
                    )
                    .scope_bindings();
                resource!(stories::cover).single();
                resource!(stories::books).scope_bindings();
                resource!(stories::books::cover).single().scope_bindings();
                resource!(stories::books::file).single().scope_bindings();
                resource!(stories::release).single();
            });
        });
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}

fn only(role: Role) -> PermissionMiddleware<User> {
    PermissionMiddleware::new(PermissionRegistrar::default(), MiddlewareKind::Role, [role.name()])
}
