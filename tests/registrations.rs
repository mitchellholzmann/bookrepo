use app::models::User;
use laravel::auth::VerificationEmail;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use spatie_honeypot::Honeypot;

const DETAILS: [(&str, &str); 4] = [
    ("name", "Taylor Otwell"),
    ("email", "Taylor@Example.com"),
    ("password", "correct horse battery"),
    ("password_confirmation", "correct horse battery"),
];

async fn sign_up_form(app: &Application, details: &[(&str, &str)], trap: &str) -> Vec<(String, String)> {
    let honeypot = app.resolve::<Honeypot>().await.fields().unwrap();

    app.travel(2.seconds());

    details
        .iter()
        .map(|(field, value)| (field.to_string(), value.to_string()))
        .chain([
            (honeypot.name_field, trap.to_owned()),
            (honeypot.timing_field, honeypot.token),
        ])
        .collect()
}

#[laravel::test]
async fn the_sign_up_page_renders(app: Application) {
    app.get("/sign-up")
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/SignUp")
        .has("honeypot.token");
}

#[laravel::test]
async fn visitors_can_sign_up(app: Application) {
    let mail = mail::fake();
    let form = sign_up_form(&app, &DETAILS, "").await;

    app.post("/sign-up")
        .form(form)
        .await
        .assert_redirect_to("/verify-email")
        .assert_authenticated();

    mail.assert_queued_where::<VerificationEmail>(|queued| queued.has_to("taylor@example.com"));

    app.assert_database_has(
        "users",
        json!({ "name": "Taylor Otwell", "email": "taylor@example.com" }),
    )
    .await;
}

#[laravel::test]
async fn an_email_address_can_only_sign_up_once(app: Application) -> laravel::Result<()> {
    create!(User::factory() { email: "taylor@example.com" }).await?;

    let form = sign_up_form(&app, &DETAILS, "").await;

    app.post("/sign-up")
        .form(form)
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    app.assert_database_count("users", 1).await;

    Ok(())
}

#[laravel::test]
async fn sign_up_needs_a_confirmed_password(app: Application) {
    let mut details = DETAILS;
    details[3].1 = "something else entirely";

    let form = sign_up_form(&app, &details, "").await;

    app.post("/sign-up")
        .form(form)
        .await
        .assert_invalid(&["password"])
        .assert_guest();

    app.assert_database_empty("users").await;
}

#[laravel::test]
async fn sign_ups_that_fill_the_hidden_field_are_ignored(app: Application) {
    let form = sign_up_form(&app, &DETAILS, "I am a bot").await;

    app.post("/sign-up")
        .from("/sign-up")
        .form(form)
        .await
        .assert_redirect_to("/sign-up")
        .assert_guest();

    app.assert_database_empty("users").await;
}

#[laravel::test]
async fn sign_ups_without_the_hidden_fields_are_ignored(app: Application) {
    app.post("/sign-up")
        .from("/sign-up")
        .form(DETAILS)
        .await
        .assert_redirect_to("/sign-up")
        .assert_guest();

    app.assert_database_empty("users").await;
}

#[laravel::test]
async fn logged_in_users_are_sent_away_from_the_sign_up_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/sign-up").acting_as(&user).await.assert_redirect_to("/");

    Ok(())
}
