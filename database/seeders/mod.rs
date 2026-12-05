use laravel::db::seeder;
use laravel::model::{create, update};
use spatie_permission::HasRoles;

use crate::models::{Role, SiteSettings, User, Writer};

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    let user = create!(User::factory() {
        name: "Test User",
        email: "test@example.com",
    })
    .await?;

    user.assign_role(Role::Admin).await?;
    user.assign_role(Role::Writer).await?;

    let writer = create!(Writer::factory() {
        user: &user,
        pen_name: "Test Writer",
    })
    .await?;

    let mut settings = SiteSettings::current().await?;
    update!(settings {
        primary_writer: &writer
    })
    .await?;

    Ok(())
}
