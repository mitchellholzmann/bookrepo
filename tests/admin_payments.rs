use app::models::{Donation, Membership, Payment, Role, Tier, User, Writer};
use laravel::model::create;
use laravel::testing::prelude::*;
use spatie_permission::HasRoles;

async fn with_role(role: Role) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    user.assign_role(role).await?;

    Ok(user)
}

/// A month of a tier of the writer with this pen name, paid by a reader called Ben.
async fn month(pen_name: &str, days_ago: i64) -> laravel::Result<Payment> {
    let writer = create!(Writer::factory() { pen_name: pen_name }).await?;
    let tier = create!(Tier::factory() { writer: &writer, name: "Patron" }).await?;
    let reader = create!(User::factory() { name: "Ben" }).await?;
    let membership = create!(Membership::factory() { user: &reader, tier: &tier }).await?;

    create!(Payment::factory() {
        user: &reader,
        writer: &writer,
        membership: &membership,
        paid_at: laravel::now().minus(days_ago.days()).timestamp(),
    })
    .await
}

/// A donation to the writer with this pen name by someone without an account.
async fn donation(pen_name: &str, days_ago: i64) -> laravel::Result<Payment> {
    let writer = create!(Writer::factory() { pen_name: pen_name }).await?;
    let donation = create!(Donation::factory() { writer: &writer, name: Some("Dee".to_string()) }).await?;

    create!(Payment {
        writer_id: writer.id,
        donation_id: Some(donation.id),
        amount: 750_u32,
        currency: "eur",
        stripe_payment_intent_id: Some(format!("pi_gift_{}", donation.id)),
        paid_at: laravel::now().minus(days_ago.days()).timestamp(),
        ..
    })
    .await
}

#[laravel::test]
async fn an_admin_sees_the_payments_of_every_writer_with_the_newest_first(app: Application) -> laravel::Result<()> {
    let admin = with_role(Role::Admin).await?;
    let for_ada = month("Ada Quill", 2).await?;
    let for_cy = donation("Cy Marlow", 1).await?;

    app.get("/admin/payments")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/payments/Index")
        .equals("auth.user.is_admin", true)
        .has_count("payments.data", 2)
        .equals("payments.data.0.id", for_cy.id)
        .equals("payments.data.0.writer", "Cy Marlow")
        .equals("payments.data.0.giver", "Dee")
        .equals("payments.data.0.amount", 750)
        .equals("payments.data.1.id", for_ada.id)
        .equals("payments.data.1.writer", "Ada Quill")
        .equals("payments.data.1.reader", "Ben")
        .equals("payments.data.1.tier", "Patron");

    Ok(())
}

#[laravel::test]
async fn all_payments_are_for_admins_only(app: Application) -> laravel::Result<()> {
    let writer = with_role(Role::Writer).await?;
    let reader = User::factory().create().await?;

    app.get("/admin/payments").await.assert_redirect_to("/login");
    app.get("/admin/payments").acting_as(&writer).await.assert_forbidden();
    app.get("/admin/payments").acting_as(&reader).await.assert_forbidden();

    app.get("/support")
        .acting_as(&writer)
        .await
        .assert_inertia()
        .equals("auth.user.is_admin", false);

    Ok(())
}
