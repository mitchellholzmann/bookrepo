use app::models::User;
use laravel::auth::ResetPasswordEmail;
use laravel::mail;
use laravel::testing::prelude::*;

const STATUS: &str = "If that email address has an account, we have sent it a link to reset the password.";

async fn reset_token(app: &Application, user: &User) -> String {
    let mail = mail::fake();

    app.post("/forgot-password")
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect();

    mail.queued::<ResetPasswordEmail>()[0].mailable().token.clone()
}

#[laravel::test]
async fn the_forgot_password_page_renders(app: Application) {
    app.get("/forgot-password")
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/ForgotPassword");
}

#[laravel::test]
async fn users_are_sent_a_reset_link(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;

    app.post("/forgot-password")
        .from("/forgot-password")
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect_to("/forgot-password")
        .assert_session_has("status", STATUS);

    mail.assert_queued_where::<ResetPasswordEmail>(|queued| queued.has_to(&user.email));

    Ok(())
}

#[laravel::test]
async fn unknown_email_addresses_get_the_same_answer(app: Application) {
    let mail = mail::fake();

    app.post("/forgot-password")
        .from("/forgot-password")
        .form([("email", "nobody@example.com")])
        .await
        .assert_redirect_to("/forgot-password")
        .assert_session_has("status", STATUS);

    mail.assert_nothing_sent();
}

#[laravel::test]
async fn the_reset_link_opens_the_new_password_form(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = reset_token(&app, &user).await;

    app.get(format!("/reset-password/{token}?email={}", user.email))
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/ResetPassword")
        .equals("token", token.as_str())
        .equals("email", user.email.as_str());

    Ok(())
}

#[laravel::test]
async fn a_link_that_is_not_valid_leads_back_to_the_request_form(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get(format!("/reset-password/not-a-real-token?email={}", user.email))
        .await
        .assert_redirect_to("/forgot-password");

    Ok(())
}

#[laravel::test]
async fn users_can_choose_a_new_password(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = reset_token(&app, &user).await;

    app.post("/reset-password")
        .form([
            ("token", token.as_str()),
            ("email", user.email.as_str()),
            ("password", "a brand new password"),
            ("password_confirmation", "a brand new password"),
        ])
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "a brand new password")])
        .await
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn a_wrong_token_does_not_change_the_password(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/reset-password")
        .form([
            ("token", "not-a-real-token"),
            ("email", user.email.as_str()),
            ("password", "a brand new password"),
            ("password_confirmation", "a brand new password"),
        ])
        .await
        .assert_invalid(&["email"]);

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_authenticated_as(&user);

    Ok(())
}
