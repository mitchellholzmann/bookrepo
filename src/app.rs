use laravel::foundation::ApplicationBuilder;
use laravel::model::Model;
use laravel::{Application, inertia, model};
use spatie_laravel_stripe_webhooks::ProcessStripeWebhookJob;
use spatie_laravel_stripe_webhooks::webhook_client::QueuedJob;
use spatie_medialibrary::MediaLibrary;

use crate::config::mail::Smtp;
use crate::config::proxies::TrustedProxies;
use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::jobs::{RecordPaidCheckout, RecordPayment, RecordRefund, SyncMembership};
use crate::mail::smtp::SmtpTransport;
use crate::models::{Book, Story, User, Writer};
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_providers(|providers| {
            providers.add(spatie_honeypot::service_provider());
            providers.add(spatie_permission::service_provider::<User, spatie_permission::Role>());
            providers.add(spatie_sluggable::service_provider());
            providers.add(spatie_medialibrary::service_provider());
            providers.add(spatie_laravel_stripe_webhooks::webhook_client::service_provider());
            providers.add(spatie_laravel_stripe_webhooks::service_provider());
        })
        .with_config(|config, _| {
            // Files of replaced and removed media are cleaned up by a queued
            // job. Keeping it on the default queue lets one worker do all work.
            config.section_mut::<spatie_medialibrary::Config>().queue_name = "default".into();

            let sync_membership = || QueuedJob::new(|webhook_call| SyncMembership { webhook_call });
            let record_paid_checkout = || QueuedJob::new(|webhook_call| RecordPaidCheckout { webhook_call });
            let record_refund = || QueuedJob::new(|webhook_call| RecordRefund { webhook_call });
            config.section_mut::<spatie_laravel_stripe_webhooks::Config>().jobs = ProcessStripeWebhookJob::default()
                .job("customer.subscription.created", sync_membership())
                .job("customer.subscription.updated", sync_membership())
                .job("customer.subscription.deleted", sync_membership())
                .job(
                    "invoice.paid",
                    QueuedJob::new(|webhook_call| RecordPayment { webhook_call }),
                )
                .job("checkout.session.completed", record_paid_checkout())
                // A payment through a bank can take days. Stripe reports this once the money is in.
                .job("checkout.session.async_payment_succeeded", record_paid_checkout())
                .job("refund.created", record_refund())
                // A refund through a bank starts as pending. Stripe reports this when it goes through.
                .job("refund.updated", record_refund());
        })
        .with_services(|app| {
            app.singleton(async |app| {
                let mut library = MediaLibrary::from_config(app.config());
                library.register_collection(Writer::META.morph, Writer::avatars());
                library.register_collection(Story::META.morph, Story::covers());
                library.register_collection(Book::META.morph, Book::covers());
                library.register_collection(Book::META.morph, Book::files());

                Ok(library)
            });

            app.mail().extend("smtp", async |app, _| {
                SmtpTransport::new(app.config().section::<Smtp>())
            });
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
