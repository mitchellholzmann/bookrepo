use app::events::DonationReceived;
use app::mail::DonationArrived;
use app::models::{Donation, Payment, Refund, Role, User, Writer};
use laravel::mail;
use laravel::model::create;
use laravel::prelude::*;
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

#[laravel::test]
async fn a_writer_hears_by_email_about_a_donation(_app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    let donation = gave(&writer, Some("Ben"), Some("Loved <b>chapter 12</b>."), 750, 0).await?;
    let mail = mail::fake();

    DonationReceived {
        donation_id: donation.id,
    }
    .dispatch()
    .await?;

    mail.assert_queued_times::<DonationArrived>(1);
    mail.assert_queued_where::<DonationArrived>(|queued| {
        queued.has_to(&user.email)
            && queued.subject() == "You received a donation of EUR 7.50"
            && queued.html().is_some_and(|html| {
                html.contains("Ben gave you EUR 7.50.")
                    // What a giver typed is shown as text, never as part of the page.
                    && html.contains("Loved &lt;b&gt;chapter 12&lt;/b&gt;.")
                    && html.contains("/writing/donations")
            })
    });

    Ok(())
}

#[laravel::test]
async fn the_email_about_a_donation_without_a_name_or_a_message_says_so(_app: Application) -> laravel::Result<()> {
    let (_, writer) = writer().await?;
    let donation = gave(&writer, None, None, 500, 0).await?;
    let mail = mail::fake();

    DonationReceived {
        donation_id: donation.id,
    }
    .dispatch()
    .await?;

    mail.assert_queued_where::<DonationArrived>(|queued| {
        queued.html().is_some_and(|html| {
            html.contains("Someone who left no name gave you EUR 5.00.") && !html.contains("They left you this message")
        })
    });

    Ok(())
}

#[laravel::test]
async fn a_writer_sees_which_donations_went_back(app: Application) -> laravel::Result<()> {
    let (user, writer) = writer().await?;
    gave(&writer, Some("Ben"), None, 500, 3).await?;
    let given_back = gave(&writer, Some("Cy"), None, 750, 1).await?;
    let payment = Payment::query()
        .filter(Payment::donation_id.eq(given_back.id))
        .first_or_fail()
        .await?;
    create!(Refund::factory() { payment: &payment, amount: 750_u32, currency: "eur" }).await?;

    app.get("/writing/donations")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("donations.data.0.id", given_back.id)
        .equals("donations.data.0.refunded", 750)
        .has("donations.data.0.refunded_at")
        .equals("donations.data.1.refunded", json!(null))
        .equals("donations.data.1.refunded_at", json!(null));

    Ok(())
}
