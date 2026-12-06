use app::models::{Chapter, Donation, Membership, Payment, Purchase, Refund, Role, Story, Tier, User, Writer};
use laravel::model::create;
use laravel::testing::prelude::*;
use spatie_permission::HasRoles;

async fn writer(pen_name: &str) -> laravel::Result<(User, Writer)> {
    let user = User::factory().create().await?;
    user.assign_role(Role::Writer).await?;

    let writer = create!(Writer::factory() { user: &user, pen_name: pen_name }).await?;

    Ok((user, writer))
}

async fn reader(name: &str) -> laravel::Result<User> {
    create!(User::factory() { name: name }).await
}

fn days_ago(days: i64) -> laravel::time::Timestamp {
    laravel::now().minus(days.days()).timestamp()
}

/// A month of the tier Patron of a writer that a reader paid for.
async fn month(writer: &Writer, reader: &User, days: i64) -> laravel::Result<Payment> {
    let tier = create!(Tier::factory() { writer: writer, name: "Patron" }).await?;
    let membership = create!(Membership::factory() { user: reader, tier: &tier }).await?;

    create!(Payment::factory() {
        user: reader,
        writer: writer,
        membership: &membership,
        amount: 500_u32,
        currency: "eur",
        paid_at: days_ago(days),
    })
    .await
}

/// A donation to a writer by a reader with an account, under the name they left with it.
async fn donation(writer: &Writer, giver: &User, name: Option<&str>, days: i64) -> laravel::Result<Payment> {
    let donation = create!(Donation::factory() {
        writer: writer,
        user_id: Some(giver.id),
        name: name.map(str::to_string),
    })
    .await?;

    create!(Payment {
        user_id: Some(giver.id),
        writer_id: writer.id,
        donation_id: Some(donation.id),
        amount: 750_u32,
        currency: "eur",
        stripe_payment_intent_id: Some(format!("pi_gift_{}", donation.id)),
        paid_at: days_ago(days),
        ..
    })
    .await
}

/// The chapter The Lamp of The Lighthouse, bought by a reader.
async fn purchase(writer: &Writer, buyer: &User, days: i64) -> laravel::Result<Payment> {
    let story = create!(Story::factory() { writer: writer, title: "The Lighthouse" }).await?;
    let chapter = create!(Chapter::factory() { story: &story, title: "The Lamp" }).await?;
    let purchase = create!(Purchase::factory() { user: buyer, story: &story, chapter_id: Some(chapter.id) }).await?;

    create!(Payment {
        user_id: Some(buyer.id),
        writer_id: writer.id,
        purchase_id: Some(purchase.id),
        amount: 150_u32,
        currency: "eur",
        stripe_payment_intent_id: Some(format!("pi_buy_{}", purchase.id)),
        paid_at: days_ago(days),
        ..
    })
    .await
}

#[laravel::test]
async fn a_writer_sees_what_readers_paid_them_with_the_newest_first(app: Application) -> laravel::Result<()> {
    let (user, ada) = writer("Ada Quill").await?;
    let (_, cy) = writer("Cy Marlow").await?;
    let ben = reader("Ben").await?;
    let for_a_month = month(&ada, &ben, 3).await?;
    let given = donation(&ada, &ben, Some("A friend"), 2).await?;
    let bought = purchase(&ada, &ben, 1).await?;
    month(&cy, &ben, 1).await?;

    app.get("/writing/payments")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/payments/Index")
        .has_count("payments.data", 3)
        .equals("payments.data.0.id", bought.id)
        .equals("payments.data.0.amount", 150)
        .equals("payments.data.0.currency", "eur")
        .equals("payments.data.0.reader", "Ben")
        .equals("payments.data.0.story", "The Lighthouse")
        .equals("payments.data.0.chapter", "The Lamp")
        .equals("payments.data.0.refunded", json!(null))
        .equals("payments.data.1.id", given.id)
        .equals("payments.data.1.donation_id", given.donation_id)
        .equals("payments.data.1.giver", "A friend")
        .equals("payments.data.2.id", for_a_month.id)
        .equals("payments.data.2.reader", "Ben")
        .equals("payments.data.2.tier", "Patron")
        .equals("payments.data.2.writer", "Ada Quill")
        .has("payments.data.2.paid_at")
        .missing("payments.data.0.email");

    Ok(())
}

#[laravel::test]
async fn a_giver_who_left_no_name_stays_without_one(app: Application) -> laravel::Result<()> {
    let (user, ada) = writer("Ada Quill").await?;
    let ben = reader("Ben").await?;
    donation(&ada, &ben, None, 1).await?;

    app.get("/writing/payments")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("payments.data.0.giver", json!(null))
        // The writer sees the name a giver chose to leave, not the one of their account.
        .equals("payments.data.0.reader", json!(null));

    Ok(())
}

#[laravel::test]
async fn a_writer_sees_what_went_back_of_a_payment(app: Application) -> laravel::Result<()> {
    let (user, ada) = writer("Ada Quill").await?;
    let ben = reader("Ben").await?;
    let payment = month(&ada, &ben, 3).await?;
    create!(Refund::factory() { payment: &payment, amount: 200_u32 }).await?;
    create!(Refund::factory() { payment: &payment, amount: 300_u32 }).await?;

    app.get("/writing/payments")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("payments.data.0.refunded", 500)
        .has("payments.data.0.refunded_at");

    Ok(())
}

#[laravel::test]
async fn the_payments_of_a_writer_come_twenty_to_a_page(app: Application) -> laravel::Result<()> {
    let (user, ada) = writer("Ada Quill").await?;
    let ben = reader("Ben").await?;

    for day in 0..21 {
        donation(&ada, &ben, None, day).await?;
    }

    app.get("/writing/payments")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("payments.data", 20)
        .has("payments.next_page_url");
    app.get("/writing/payments?page=2")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("payments.data", 1);

    Ok(())
}

#[laravel::test]
async fn the_payments_are_for_writers_only(app: Application) -> laravel::Result<()> {
    let ben = reader("Ben").await?;

    app.get("/writing/payments").await.assert_redirect_to("/login");
    app.get("/writing/payments").acting_as(&ben).await.assert_forbidden();

    Ok(())
}
