use laravel::mail::{Email, SentMessage, Transport};
use lettre::address::Envelope;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};

use crate::config::mail::{Encryption, Smtp};

pub struct SmtpTransport {
    server: AsyncSmtpTransport<Tokio1Executor>,
}

impl SmtpTransport {
    pub fn new(smtp: &Smtp) -> laravel::Result<Self> {
        let server = match smtp.encryption {
            Encryption::StartTls => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&smtp.host)?,
            Encryption::Tls => AsyncSmtpTransport::<Tokio1Executor>::relay(&smtp.host)?,
            Encryption::None => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&smtp.host),
        };
        let mut server = server.port(smtp.port());

        if let (Some(username), Some(password)) = (&smtp.username, &smtp.password) {
            server = server.credentials(Credentials::new(username.clone(), password.clone()));
        }

        Ok(Self { server: server.build() })
    }
}

impl Transport for SmtpTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let recipients = email
            .to()
            .iter()
            .chain(email.cc())
            .chain(email.bcc())
            .map(|recipient| recipient.email().parse())
            .collect::<Result<Vec<_>, _>>()?;
        let envelope = Envelope::new(Some(email.from().email().parse()?), recipients)?;

        self.server.send_raw(&envelope, &email.to_mime().await?).await?;

        Ok(SentMessage::default())
    }
}
