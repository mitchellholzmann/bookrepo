use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

#[derive(Clone, Section)]
pub struct Stripe {
    /// The publishable key, which the payment form in the browser uses.
    #[env("STRIPE_KEY")]
    key: Option<String>,

    /// The secret key, for calls from the server.
    #[env("STRIPE_SECRET")]
    secret: Option<String>,
}

impl Stripe {
    pub fn key(&self) -> Option<&str> {
        self.key.as_deref().filter(|key| !key.is_empty())
    }

    pub fn secret(&self) -> Option<&str> {
        self.secret.as_deref().filter(|secret| !secret.is_empty())
    }

    /// Whether the site can take payments.
    pub fn is_set(&self) -> bool {
        self.key().is_some() && self.secret().is_some()
    }
}
