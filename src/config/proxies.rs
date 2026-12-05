use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct TrustedProxies {
    #[env("TRUSTED_PROXIES", separator = ",")]
    pub addresses: Vec<String>,
}
