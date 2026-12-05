use app::models::{Role, SiteSettings, User, Writer};
use laravel::auth::MustVerifyEmail;
use laravel::model::create;
use laravel::testing::prelude::*;
use spatie_permission::HasRoles;

async fn account(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

#[laravel::test]
async fn setup_creates_one_account_that_is_admin_and_writer(app: Application) -> laravel::Result<()> {
    app.command("setup")
        .expects_question("Name of the admin", "Taylor Otwell")
        .expects_question("Email address of the admin", "Taylor@Example.com")
        .expects_password("Password for the admin", "correct horse battery")
        .expects_confirmation("Is the admin also the writer?", true)
        .expects_question("Pen name of the writer", "T. Otwell")
        .await
        .assert_successful();

    let admin = account("taylor@example.com").await?;

    assert!(admin.has_verified_email());
    assert!(admin.has_all_roles([Role::Admin, Role::Writer]).await?);
    assert_eq!(admin.writer().first_or_fail().await?.pen_name, "T. Otwell");

    app.post("/login")
        .form([("email", "taylor@example.com"), ("password", "correct horse battery")])
        .await
        .assert_authenticated_as(&admin);

    Ok(())
}

#[laravel::test]
async fn setup_can_create_a_separate_writer(app: Application) -> laravel::Result<()> {
    app.command("setup")
        .expects_question("Name of the admin", "Taylor Otwell")
        .expects_question("Email address of the admin", "taylor@example.com")
        .expects_password("Password for the admin", "correct horse battery")
        .expects_confirmation("Is the admin also the writer?", false)
        .expects_question("Name of the writer", "Abigail Otwell")
        .expects_question("Email address of the writer", "abigail@example.com")
        .expects_password("Password for the writer", "another long password")
        .expects_question("Pen name of the writer", "Abigail Otwell")
        .await
        .assert_successful();

    let admin = account("taylor@example.com").await?;
    let writer = account("abigail@example.com").await?;

    assert_eq!(admin.get_role_names().await?, ["admin"]);
    assert_eq!(writer.get_role_names().await?, ["writer"]);
    assert_eq!(Writer::query().first_or_fail().await?.user_id, writer.id);

    Ok(())
}

#[laravel::test]
async fn setup_puts_the_writer_on_the_home_page(app: Application) -> laravel::Result<()> {
    app.command("setup")
        .expects_question("Name of the admin", "Taylor Otwell")
        .expects_question("Email address of the admin", "taylor@example.com")
        .expects_password("Password for the admin", "correct horse battery")
        .expects_confirmation("Is the admin also the writer?", true)
        .expects_question("Pen name of the writer", "T. Otwell")
        .await
        .assert_successful();

    let writer = Writer::query().first_or_fail().await?;

    assert_eq!(SiteSettings::current().await?.primary_writer_id, Some(writer.id));
    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("writer.pen_name", "T. Otwell");

    Ok(())
}

#[laravel::test]
async fn setup_does_nothing_when_there_is_an_admin(app: Application) -> laravel::Result<()> {
    let admin = User::factory().create().await?;
    admin.assign_role(Role::Admin).await?;

    app.command("setup")
        .await
        .assert_successful()
        .assert_error_output_contains("already has an admin");

    app.assert_database_count("users", 1).await;

    Ok(())
}

#[laravel::test]
async fn setup_refuses_an_email_address_that_is_taken(app: Application) -> laravel::Result<()> {
    let reader = create!(User::factory() {
        email: "taylor@example.com"
    })
    .await?;

    app.command("setup")
        .expects_question("Name of the admin", "Taylor Otwell")
        .expects_question("Email address of the admin", "taylor@example.com")
        .expects_password("Password for the admin", "correct horse battery")
        .expects_confirmation("Is the admin also the writer?", true)
        .expects_question("Pen name of the writer", "Taylor Otwell")
        .await
        .assert_failed()
        .assert_error_output_contains("already exists");

    assert!(reader.get_role_names().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn setup_creates_nothing_when_the_writer_cannot_be_created(app: Application) {
    app.command("setup")
        .expects_question("Name of the admin", "Taylor Otwell")
        .expects_question("Email address of the admin", "taylor@example.com")
        .expects_password("Password for the admin", "correct horse battery")
        .expects_confirmation("Is the admin also the writer?", false)
        .expects_question("Name of the writer", "Abigail Otwell")
        .expects_question("Email address of the writer", "Taylor@example.com")
        .expects_password("Password for the writer", "another long password")
        .expects_question("Pen name of the writer", "Abigail Otwell")
        .await
        .assert_failed()
        .assert_error_output_contains("different email addresses");

    app.assert_database_empty("users").await;
}
