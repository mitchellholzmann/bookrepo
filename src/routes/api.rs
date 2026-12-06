use laravel::prelude::*;
use serde_json::json;
use spatie_laravel_stripe_webhooks::stripe_webhooks;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    // Stripe reports payments here. Every request is checked against STRIPE_WEBHOOK_SECRET.
    route.post("/stripe/webhook", stripe_webhooks);

    route.fallback(async || laravel::abort(404));
}
