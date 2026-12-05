use laravel::console::{Console, command};
use laravel::container::Inject;
use laravel::db;
use laravel::model::{create, update};
use spatie_permission::{HasRoles, PermissionRegistrar, Scope};

use crate::models::{Role, SiteSettings, User, Writer};

struct NewAccount {
    name: String,
    email: String,
    password: String,
}

/// Create the first admin and writer.
#[command("setup")]
async fn setup(console: &mut Console, registrar: Inject<PermissionRegistrar>) -> laravel::Result<u8> {
    let scope = Scope {
        guard: &registrar.config().default_guard,
        team: None,
    };
    let admins = registrar
        .query_role(&scope, &[Role::Admin.into()], false, User::query())
        .await?;

    if admins.exists().await? {
        console.info("This site already has an admin, so there is nothing to set up.");

        return Ok(0);
    }

    let admin = ask_for_account(console, "admin").await?;
    let writer = if console.confirm("Is the admin also the writer?").default(true).await? {
        None
    } else {
        Some(ask_for_account(console, "writer").await?)
    };
    let pen_name = console
        .ask("Pen name of the writer")
        .default(&writer.as_ref().unwrap_or(&admin).name)
        .required(true)
        .await?;

    for account in [Some(&admin), writer.as_ref()].into_iter().flatten() {
        if User::query().filter(User::email.eq(&account.email)).exists().await? {
            console.error(format!(
                "An account with the email address {} already exists.",
                account.email
            ));

            return Ok(1);
        }
    }

    if writer.as_ref().is_some_and(|writer| writer.email == admin.email) {
        console.error("The admin and the writer need different email addresses.");

        return Ok(1);
    }

    db::transaction(async |_| {
        let admin = create_account(&admin).await?;
        admin.assign_role(Role::Admin).await?;

        let writer = match &writer {
            Some(writer) => create_account(writer).await?,
            None => admin,
        };
        writer.assign_role(Role::Writer).await?;
        let writer = create!(Writer {
            user: &writer,
            pen_name: &pen_name,
        })
        .await?;

        let mut settings = SiteSettings::current().await?;
        update!(settings {
            primary_writer: &writer
        })
        .await?;

        Ok(())
    })
    .await?;

    console.success("The site is set up. You can log in now.");

    Ok(0)
}

async fn ask_for_account(console: &mut Console, who: &str) -> laravel::Result<NewAccount> {
    let name = console.ask(format!("Name of the {who}")).required(true).await?;
    let email = console
        .ask(format!("Email address of the {who}"))
        .required(true)
        .validate(|email: &String| {
            if email.contains('@') {
                Ok(())
            } else {
                Err("Enter an email address.")
            }
        })
        .await?
        .to_lowercase();
    let password = console
        .password(format!("Password for the {who}"))
        .required(true)
        .validate(|password: &String| {
            if password.len() >= 8 {
                Ok(())
            } else {
                Err("Use at least eight characters.")
            }
        })
        .await?;

    Ok(NewAccount { name, email, password })
}

async fn create_account(account: &NewAccount) -> laravel::Result<User> {
    create!(User {
        name: &account.name,
        email: &account.email,
        email_verified_at: laravel::now(),
        password: &account.password,
    })
    .await
}
