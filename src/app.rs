use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

use crate::config::proxies::TrustedProxies;
use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_providers(|providers| {
            providers.add(spatie_honeypot::service_provider());
            providers.add(spatie_permission::service_provider::<User, spatie_permission::Role>());
            providers.add(spatie_sluggable::service_provider());
        })
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, config| {
            middleware
                .try_trust_proxies(&config.section::<TrustedProxies>().addresses)
                .expect("TRUSTED_PROXIES must be a comma-separated list of IP addresses or networks, or *");

            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
