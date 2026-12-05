use std::str::FromStr;

use laravel::config::mail::{Mail, MailerConfig};
use laravel::config::{self, Env, Section};

#[config::section]
fn mail(env: &Env) -> Mail {
    let mut mail = Mail::from_env(env);

    mail.add_mailer("smtp", MailerConfig::custom("smtp"));

    mail
}

#[derive(Clone, Section)]
pub struct Smtp {
    #[env("MAIL_HOST", default = "127.0.0.1")]
    pub host: String,
    #[env("MAIL_PORT")]
    pub port: Option<u16>,
    #[env("MAIL_USERNAME")]
    pub username: Option<String>,
    #[env("MAIL_PASSWORD")]
    pub password: Option<String>,
    #[env("MAIL_ENCRYPTION")]
    pub encryption: Encryption,
}

impl Smtp {
    pub fn port(&self) -> u16 {
        self.port.unwrap_or(match self.encryption {
            Encryption::StartTls => 587,
            Encryption::Tls => 465,
            Encryption::None => 25,
        })
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Encryption {
    /// Connect in plain text and switch to TLS before anything else is sent.
    #[default]
    StartTls,
    /// Use TLS from the first byte.
    Tls,
    /// Never use TLS. Only meant for a mail catcher on the same machine.
    None,
}

impl FromStr for Encryption {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.to_ascii_lowercase().as_str() {
            "starttls" => Ok(Self::StartTls),
            "tls" => Ok(Self::Tls),
            "none" => Ok(Self::None),
            _ => Err("expected `starttls`, `tls` or `none`"),
        }
    }
}
