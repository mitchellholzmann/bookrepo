use app::models::{Role, User};
use laravel::testing::prelude::*;
use spatie_permission::HasRoles;

#[laravel::test]
async fn new_accounts_have_no_roles(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    assert!(user.get_role_names().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn an_account_can_be_made_writer_and_admin(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    user.assign_role(Role::Writer).await?;

    assert!(user.has_role(Role::Writer).await?);
    assert!(!user.has_role(Role::Admin).await?);

    user.assign_role(Role::Admin).await?;

    assert_eq!(user.get_role_names().await?, ["admin", "writer"]);

    Ok(())
}

#[laravel::test]
async fn deleting_an_account_removes_its_roles(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    user.assign_role(Role::Writer).await?;

    user.delete().await?;

    app.assert_database_empty("model_has_roles").await;

    Ok(())
}
