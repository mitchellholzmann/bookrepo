use app::models::User;
use laravel::auth::{MustVerifyEmail, VerificationEmail};
use laravel::mail;
use laravel::testing::prelude::*;

#[laravel::test]
async fn unverified_users_are_asked_to_verify_their_email(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;

    app.get("/verify-email")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/VerifyEmail")
        .equals("email", user.email.as_str());

    Ok(())
}

#[laravel::test]
async fn verified_users_skip_the_notice(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/verify-email").acting_as(&user).await.assert_redirect_to("/");

    Ok(())
}

#[laravel::test]
async fn guests_have_to_log_in_first(app: Application) {
    app.get("/verify-email").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn users_can_ask_for_a_new_link(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().unverified().create().await?;

    app.post("/verify-email")
        .from("/verify-email")
        .acting_as(&user)
        .await
        .assert_redirect_to("/verify-email")
        .assert_session_has("status", "We have sent you a new verification link.");

    mail.assert_queued_where::<VerificationEmail>(|queued| queued.has_to(&user.email));

    Ok(())
}

#[laravel::test]
async fn verified_users_are_not_sent_another_link(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;

    app.post("/verify-email").acting_as(&user).await.assert_redirect_to("/");

    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn users_can_verify_their_email(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().unverified().create().await?;

    app.post("/verify-email").acting_as(&user).await.assert_redirect();

    let emails = mail.queued::<VerificationEmail>();
    let link = &emails[0].mailable().url;

    app.get(link)
        .acting_as(&user)
        .await
        .assert_redirect_to("/")
        .assert_session_has("status", "Your email address is verified.");

    assert!(User::find_or_fail(user.id).await?.has_verified_email());

    Ok(())
}

#[laravel::test]
async fn a_changed_link_does_not_verify(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().unverified().create().await?;

    app.post("/verify-email").acting_as(&user).await.assert_redirect();

    let emails = mail.queued::<VerificationEmail>();
    let link = format!("{}0", emails[0].mailable().url);

    app.get(&link)
        .acting_as(&user)
        .await
        .assert_redirect_to("/verify-email");

    assert!(!User::find_or_fail(user.id).await?.has_verified_email());

    Ok(())
}
