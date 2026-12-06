use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Payments {
    #[env("CURRENCY", default = "usd")]
    currency: String,
}

impl Payments {
    /// The currency of every price on the site, as a three-letter code in lower case.
    pub fn currency(&self) -> String {
        self.currency.trim().to_lowercase()
    }
}
