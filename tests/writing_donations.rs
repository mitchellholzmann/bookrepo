use app::models::{Donation, Payment, Role, User, Writer};
use laravel::model::create;
use laravel::testing::prelude::*;
use spatie_permission::HasRoles;

async fn writer() -> laravel::Result<(User, Writer)> {
    let user = User::factory().create().await?;
    user.assign_role(Role::Writer).await?;

    let writer = create!(Writer::factory() { user: &user }).await?;

    Ok((user, writer))
}

/// A donation to a writer that was paid some days ago.
async fn gave(
    writer: &Writer,
    name: Option<&str>,
    message: Option<&str>,
    amount: u32,
    days_ago: i64,
) -> laravel::Result<Donation> {
    let donation = create!(Donation::factory() {
        writer: writer,
        name: name.map(str::to_string),
        message: message.map(str::to_string),
    })
    .await?;

    create!(Payment {
        writer_id: writer.id,
        donation_id: Some(donation.id),
        amount: amount,
        currency: "eur",
        stripe_payment_intent_id: Some(format!("pi_gift_{}", donation.id)),
        paid_at: laravel::now().minus(days_ago.days()).timestamp(),
        ..
    })
    .await?;

    Ok(donation)
}

#[laravel::test]
async fn a_writer_sees_the_donations_they_received_with_the_newest_first(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    let another_writer = Writer::factory().create().await?;
    let older = gave(&writer, None, None, 500, 9).await?;
    let newest = gave(&writer, Some("Ben"), Some("Thank you for the last chapter."), 750, 1).await?;
    gave(&another_writer, Some("Cy"), Some("Not for these eyes."), 900, 2).await?;

    app.get("/writing/donations")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/donations/Index")
        .has_count("donations.data", 2)
        .equals("donations.data.0.id", newest.id)
        .equals("donations.data.0.name", "Ben")
        .equals("donations.data.0.message", "Thank you for the last chapter.")
        .equals("donations.data.0.amount", 750)
        .equals("donations.data.0.currency", "eur")
        .has("donations.data.0.paid_at")
        .equals("donations.data.1.id", older.id)
        .equals("donations.data.1.name", json!(null))
        .equals("donations.data.1.message", json!(null))
        // The address of a giver is for the receipt, not for the writer.
        .missing("donations.data.0.email");

    Ok(())
}

#[laravel::test]
async fn the_donations_come_twenty_to_a_page(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;

    for day in 0..21 {
        gave(&writer, None, None, 500, day).await?;
    }

    app.get("/writing/donations")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("donations.data", 20)
        .has("donations.next_page_url");
    app.get("/writing/donations?page=2")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("donations.data", 1);

    Ok(())
}

#[laravel::test]
async fn the_donations_are_for_writers(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;

    app.get("/writing/donations").await.assert_redirect_to("/login");
    app.get("/writing/donations")
        .acting_as(&reader)
        .await
        .assert_forbidden();

    Ok(())
}
