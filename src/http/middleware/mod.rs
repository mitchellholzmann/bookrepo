mod handle_inertia_requests;

use laravel::http::{Next, middleware};
use laravel::prelude::*;
use spatie_honeypot::{Honeypot, ProtectAgainstSpam, RedirectBackResponder};

pub use handle_inertia_requests::HandleInertiaRequests;

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}

#[middleware]
pub async fn protect_against_spam(
    honeypot: Inject<Honeypot>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    ProtectAgainstSpam::new((*honeypot).clone())
        .respond_with(RedirectBackResponder)
        .handle(request, next)
        .await
}
