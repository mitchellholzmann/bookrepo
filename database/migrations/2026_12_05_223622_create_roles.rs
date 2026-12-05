use crate::models::Role;
use laravel::db::AnyTransaction;
use spatie_permission::PermissionRegistrar;

pub async fn migrate(_tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let registrar = laravel::resolve::<PermissionRegistrar>().await?;
    let guard = registrar.config().default_guard.clone();

    for role in Role::ALL {
        registrar.create_role(role.name(), &guard, None).await?;
    }

    Ok(())
}
