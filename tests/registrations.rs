use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

const DETAILS: [(&str, &str); 4] = [
    ("name", "Taylor Otwell"),
    ("email", "Taylor@Example.com"),
    ("password", "correct horse battery"),
    ("password_confirmation", "correct horse battery"),
];

#[laravel::test]
async fn the_sign_up_page_renders(app: Application) {
    app.get("/sign-up")
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/SignUp");
}

#[laravel::test]
async fn visitors_can_sign_up(app: Application) {
    app.post("/sign-up")
        .form(DETAILS)
        .await
        .assert_redirect_to("/")
        .assert_authenticated();

    app.assert_database_has(
        "users",
        json!({ "name": "Taylor Otwell", "email": "taylor@example.com" }),
    )
    .await;
}

#[laravel::test]
async fn an_email_address_can_only_sign_up_once(app: Application) -> laravel::Result<()> {
    create!(User::factory() {
        email: "taylor@example.com"
    })
    .await?;

    app.post("/sign-up")
        .form(DETAILS)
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

    app.post("/sign-up")
        .form(details)
        .await
        .assert_invalid(&["password"])
        .assert_guest();

    app.assert_database_empty("users").await;
}

#[laravel::test]
async fn logged_in_users_are_sent_away_from_the_sign_up_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/sign-up").acting_as(&user).await.assert_redirect_to("/");

    Ok(())
}
