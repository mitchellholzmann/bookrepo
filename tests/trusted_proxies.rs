use app::models::User;
use laravel::auth::VerificationEmail;
use laravel::mail;
use laravel::testing::prelude::*;

fn behind_a_proxy() -> Application {
    app::testing::configure().with_env("TRUSTED_PROXIES", "*").create()
}

async fn emailed_link(app: &Application) -> laravel::Result<String> {
    let mail = mail::fake();
    let user = User::factory().unverified().create().await?;

    app.post("/verify-email")
        .header("x-forwarded-proto", "https")
        .acting_as(&user)
        .await
        .assert_redirect();

    Ok(mail.queued::<VerificationEmail>()[0].mailable().url.clone())
}

#[laravel::test(app = behind_a_proxy)]
async fn links_use_https_behind_a_trusted_proxy(app: Application) -> laravel::Result<()> {
    assert!(emailed_link(&app).await?.starts_with("https://"));

    Ok(())
}

#[laravel::test]
async fn forwarded_headers_are_ignored_without_a_trusted_proxy(app: Application) -> laravel::Result<()> {
    assert!(emailed_link(&app).await?.starts_with("http://"));

    Ok(())
}
