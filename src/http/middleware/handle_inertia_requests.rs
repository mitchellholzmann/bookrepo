use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;
use spatie_permission::HasRoles;

use crate::models::{Role, User};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user = match request.user::<User>().await? {
            Some(user) => Some(json!({
                "name": user.name,
                "is_writer": user.writer().exists().await?,
                "is_admin": user.has_role(Role::Admin).await?,
            })),
            None => None,
        };

        Ok(props! {
            name => laravel::config().app.name.clone(),
            auth => json!({ "user": user }),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
