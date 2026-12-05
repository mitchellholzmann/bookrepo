use std::io::{self, BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{OnceLock, mpsc};
use std::thread;
use std::time::Duration;

use app::models::User;
use laravel::testing::prelude::*;

static MAIL_SERVER: OnceLock<TcpListener> = OnceLock::new();

#[derive(Debug, Default)]
struct Delivery {
    sender: String,
    recipients: Vec<String>,
    message: String,
}

fn mail_server() -> &'static TcpListener {
    MAIL_SERVER.get_or_init(|| TcpListener::bind("127.0.0.1:0").expect("a free port for the mail server"))
}

fn with_the_smtp_mailer() -> Application {
    let port = mail_server().local_addr().expect("the mail server's address").port();

    app::testing::configure()
        .with_env("MAIL_MAILER", "smtp")
        .with_env("MAIL_HOST", "127.0.0.1")
        .with_env("MAIL_PORT", port.to_string())
        .with_env("MAIL_ENCRYPTION", "none")
        .with_env("MAIL_FROM_ADDRESS", "books@example.com")
        .create()
}

fn address(path: &str) -> String {
    path.trim_matches(['<', '>']).to_owned()
}

fn receive_one_email(server: &TcpListener) -> io::Result<Delivery> {
    let (mut connection, _) = server.accept()?;
    let mut lines = BufReader::new(connection.try_clone()?).lines();
    let mut delivery = Delivery::default();

    connection.write_all(b"220 localhost\r\n")?;

    while let Some(line) = lines.next().transpose()? {
        if line == "QUIT" {
            connection.write_all(b"221 bye\r\n")?;
            break;
        }

        if let Some(sender) = line.strip_prefix("MAIL FROM:") {
            delivery.sender = address(sender);
        } else if let Some(recipient) = line.strip_prefix("RCPT TO:") {
            delivery.recipients.push(address(recipient));
        } else if line == "DATA" {
            connection.write_all(b"354 go ahead\r\n")?;

            for line in lines.by_ref() {
                let line = line?;
                if line == "." {
                    break;
                }
                delivery.message.push_str(&line);
                delivery.message.push('\n');
            }
        }

        connection.write_all(b"250 ok\r\n")?;
    }

    Ok(delivery)
}

#[laravel::test(app = with_the_smtp_mailer)]
async fn emails_are_delivered_to_the_mail_server(app: Application) -> laravel::Result<()> {
    let (deliveries, delivered) = mpsc::channel();
    thread::spawn(move || deliveries.send(receive_one_email(mail_server())));

    let user = User::factory().create().await?;

    app.post("/forgot-password")
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect();

    let delivery = delivered.recv_timeout(Duration::from_secs(10))??;

    assert_eq!(delivery.sender, "books@example.com");
    assert_eq!(delivery.recipients, [user.email.as_str()]);
    assert!(delivery.message.contains("Subject: Reset your password"));
    assert!(delivery.message.contains("/reset-password/"));

    Ok(())
}
