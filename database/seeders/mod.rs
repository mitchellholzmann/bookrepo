use laravel::db::seeder;
use laravel::model::create;
use spatie_permission::HasRoles;

use crate::models::{Role, User, Writer};

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    let user = create!(User::factory() {
        name: "Test User",
        email: "test@example.com",
    })
    .await?;

    user.assign_role(Role::Admin).await?;
    user.assign_role(Role::Writer).await?;

    create!(Writer::factory() {
        user: &user,
        pen_name: "Test Writer",
    })
    .await?;

    Ok(())
}
