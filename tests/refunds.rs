use std::collections::BTreeMap;

use app::jobs::RecordRefund;
use app::mail::{MembershipOver, PaymentRefunded};
use app::models::{
    Book, Chapter, Contribution, Donation, Goal, Membership, Payment, Purchase, Refund, ReleaseMode, Share, Story,
    Tier, User, Writer,
};
use laravel::http::Method;
use laravel::http::client::{self, HttpFake};
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;
use spatie_laravel_stripe_webhooks::webhook_client::WebhookCall;

const REFUNDED_AT: i64 = 1_796_579_667;

fn taking_payments() -> Application {
    app::testing::configure()
        .with_envs([("STRIPE_KEY", "pk_test_example"), ("STRIPE_SECRET", "sk_test_example")])
        .create()
}

/// A donation of 7.50 to Ada Quill. Stripe knows its payment as `pi_gift`.
async fn donation() -> laravel::Result<Payment> {
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let donation = create!(Donation::factory() { writer: &writer }).await?;

    create!(Payment {
        writer_id: writer.id,
        donation_id: Some(donation.id),
        amount: 750_u32,
        currency: "eur",
        stripe_payment_intent_id: Some("pi_gift".to_string()),
        paid_at: laravel::now().minus(2.days()).timestamp(),
        ..
    })
    .await
}

/// A story of Ada Quill whose two chapters stay closed for a month, and a reader who bought
/// either the second chapter or the whole story for 12.00. Stripe knows the payment as `pi_buy`.
async fn bought(whole_story: bool) -> laravel::Result<(User, Vec<Chapter>)> {
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let story = create!(Story::factory() {
        writer: &writer,
        title: "The Lighthouse",
        release_mode: ReleaseMode::ByDays,
        public_wait: 30u32,
    })
    .await?;
    let mut chapters = Vec::new();

    for position in 1..=2 {
        chapters.push(
            create!(Chapter::factory() {
                story: &story,
                position: position,
                published_at: Some(laravel::now().minus(1.day()).timestamp()),
            })
            .await?,
        );
    }

    let reader = User::factory().create().await?;
    let purchase = create!(Purchase::factory() {
        user: &reader,
        story: &story,
        chapter_id: (!whole_story).then_some(chapters[1].id),
    })
    .await?;

    create!(Payment {
        user_id: Some(reader.id),
        writer_id: writer.id,
        purchase_id: Some(purchase.id),
        amount: 1200_u32,
        currency: "eur",
        stripe_payment_intent_id: Some("pi_buy".to_string()),
        paid_at: laravel::now().timestamp(),
        ..
    })
    .await?;

    Ok((reader, chapters))
}

/// The page a reader gets when they open a chapter: the chapter itself, or the one that says it is closed.
async fn opens(app: &Application, reader: &User, chapter: &Chapter, component: &str) {
    app.get(format!("/stories/the-lighthouse/chapters/{}", chapter.id))
        .acting_as(reader)
        .await
        .assert_inertia()
        .component(component);
}

/// A reader who has the tier Patron of Ada Quill as `sub_ben` and paid for two months of it.
/// Stripe knows the payment for the first month as `pi_first` and the one for this month as `pi_newest`.
async fn member() -> laravel::Result<(User, Tier, Membership)> {
    let reader = User::factory().create().await?;
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let tier = create!(Tier::factory() { writer: &writer, name: "Patron" }).await?;
    let membership = create!(Membership::factory() {
        user: &reader,
        tier: &tier,
        stripe_subscription_id: "sub_ben",
    })
    .await?;

    for (invoice, days_ago) in [("in_first", 32), ("in_newest", 2)] {
        create!(Payment::factory() {
            user: &reader,
            writer: &writer,
            membership: &membership,
            stripe_invoice_id: invoice,
            paid_at: laravel::now().minus(days_ago.days()).timestamp(),
        })
        .await?;
    }

    Ok((reader, tier, membership))
}

/// Stripe around the membership `sub_ben`: which invoice each of its two payments paid,
/// and the subscription as it is once it has been ended.
fn stripe_with_a_membership(reader: &User, tier: &Tier) -> HttpFake {
    let now = laravel::now().timestamp().as_second();
    let paid = |invoice: &str| json!({ "object": "list", "has_more": false, "data": [{ "id": "inpay_test", "invoice": invoice, "status": "paid" }] });

    client::fake()
        .with("api.stripe.com/v1/invoice_payments*pi_first*", paid("in_first"))
        .with("api.stripe.com/v1/invoice_payments*pi_newest*", paid("in_newest"))
        .with(
            "api.stripe.com/v1/subscriptions/sub_ben",
            json!({
                "id": "sub_ben",
                "status": "canceled",
                "cancel_at_period_end": false,
                "ended_at": now,
                "metadata": { "user_id": reader.id.to_string(), "tier_id": tier.id.to_string() },
                "items": { "data": [{
                    "id": "si_ben",
                    "current_period_start": now - 2 * 86_400,
                    "current_period_end": now + 28 * 86_400,
                    "price": { "unit_amount": 500, "currency": "usd" },
                }] },
            }),
        )
        .prevent_stray_requests()
}

fn ended_at_stripe(http: &HttpFake) -> usize {
    http.sent()
        .iter()
        .filter(|request| request.method() == Method::DELETE && request.url().ends_with("/v1/subscriptions/sub_ben"))
        .count()
}

/// A refund of a payment, as Stripe reports it.
fn refund(id: &str, payment_intent: &str, amount: u32, status: &str) -> Value {
    json!({
        "id": id,
        "object": "refund",
        "amount": amount,
        "charge": "ch_test",
        "created": REFUNDED_AT,
        "currency": "eur",
        "metadata": {},
        "payment_intent": payment_intent,
        "reason": null,
        "status": status,
    })
}

/// Stripe, knowing no invoice for any payment.
fn stripe() -> HttpFake {
    client::fake()
        .with(
            "api.stripe.com/v1/invoice_payments*",
            json!({ "object": "list", "has_more": false, "data": [] }),
        )
        .prevent_stray_requests()
}

/// Stripe reports a refund.
async fn report(app: &Application, kind: &str, refund: Value) {
    let moment = laravel::now().timestamp().to_string();

    app.job(RecordRefund {
        webhook_call: WebhookCall {
            id: 1,
            name: "stripe".into(),
            url: "http://localhost/api/stripe/webhook".into(),
            headers: BTreeMap::new(),
            payload: json!({ "id": "evt_test", "type": kind, "data": { "object": refund } }),
            attachments: None,
            exception: None,
            created_at: moment.clone(),
            updated_at: moment,
        },
    })
    .await
    .assert_succeeded();
}

#[laravel::test(app = taking_payments)]
async fn a_refund_that_stripe_reports_is_kept_with_its_payment(app: Application) -> laravel::Result<()> {
    let payment = donation().await?;
    let http = stripe();

    report(&app, "refund.created", refund("re_gift", "pi_gift", 750, "succeeded")).await;

    let kept = Refund::query().first_or_fail().await?;

    assert_eq!(kept.payment_id, payment.id);
    assert_eq!(kept.amount, 750);
    assert_eq!(kept.currency, "eur");
    assert_eq!(kept.stripe_refund_id, "re_gift");
    assert_eq!(kept.refunded_at, Timestamp::from_second(REFUNDED_AT)?);

    // A payment that was made once is known by Stripe's id of it, so Stripe is not asked anything.
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn the_refund_of_a_month_of_a_membership_is_found_through_its_invoice(app: Application) -> laravel::Result<()> {
    let (reader, tier, _) = member().await?;
    let http = stripe_with_a_membership(&reader, &tier);
    let first_month = Payment::query()
        .filter(Payment::stripe_invoice_id.eq("in_first"))
        .first_or_fail()
        .await?;

    report(&app, "refund.created", refund("re_first", "pi_first", 500, "succeeded")).await;

    app.assert_database_has(
        "refunds",
        json!({ "payment_id": first_month.id, "amount": 500, "stripe_refund_id": "re_first" }),
    )
    .await;
    http.assert_sent(|request| {
        request.url().contains("/v1/invoice_payments")
            && request.url().contains("pi_first")
            && request.url().contains("status=paid")
    });

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_refund_is_kept_once_however_often_stripe_reports_it(app: Application) -> laravel::Result<()> {
    donation().await?;
    let _http = stripe();

    report(&app, "refund.created", refund("re_gift", "pi_gift", 750, "pending")).await;
    report(&app, "refund.updated", refund("re_gift", "pi_gift", 750, "succeeded")).await;
    report(&app, "refund.updated", refund("re_gift", "pi_gift", 750, "succeeded")).await;

    app.assert_database_count("refunds", 1).await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_payment_can_be_given_back_in_parts(app: Application) -> laravel::Result<()> {
    let payment = donation().await?;
    let _http = stripe();

    report(&app, "refund.created", refund("re_part", "pi_gift", 250, "succeeded")).await;
    report(&app, "refund.created", refund("re_rest", "pi_gift", 500, "succeeded")).await;

    app.assert_database_has("refunds", json!({ "payment_id": payment.id, "amount": 250 }))
        .await;
    app.assert_database_has("refunds", json!({ "payment_id": payment.id, "amount": 500 }))
        .await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_refund_that_did_not_go_through_or_is_of_an_unknown_payment_is_left_alone(
    app: Application,
) -> laravel::Result<()> {
    donation().await?;
    let _http = stripe();

    for status in ["failed", "canceled", "requires_action"] {
        report(&app, "refund.updated", refund("re_gift", "pi_gift", 750, status)).await;
    }
    report(&app, "refund.created", refund("re_other", "pi_other", 750, "succeeded")).await;

    let mut without_payment = refund("re_loose", "pi_gift", 750, "succeeded");
    without_payment["payment_intent"] = json!(null);
    report(&app, "refund.created", without_payment).await;

    app.assert_database_count("refunds", 0).await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_bought_chapter_closes_again_when_its_payment_is_given_back(app: Application) -> laravel::Result<()> {
    let (reader, chapters) = bought(false).await?;
    let _http = stripe();

    opens(&app, &reader, &chapters[1], "stories/chapters/Show").await;

    report(&app, "refund.created", refund("re_buy", "pi_buy", 1200, "succeeded")).await;

    opens(&app, &reader, &chapters[1], "stories/chapters/Locked").await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_bought_story_closes_again_when_its_payment_is_given_back(app: Application) -> laravel::Result<()> {
    let (reader, chapters) = bought(true).await?;
    let _http = stripe();

    report(&app, "refund.created", refund("re_buy", "pi_buy", 1200, "succeeded")).await;

    for chapter in &chapters {
        opens(&app, &reader, chapter, "stories/chapters/Locked").await;
    }
    app.get("/stories/the-lighthouse")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("bought", false);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_bought_book_is_taken_back_when_its_payment_is_given_back(app: Application) -> laravel::Result<()> {
    let (reader, chapters) = bought(true).await?;
    let book = create!(Book::factory() {
        story_id: chapters[0].story_id,
        title: "The Lighthouse, part one",
        last_chapter_id: Some(chapters[0].id),
        on_sale: true,
    })
    .await?;
    let mut purchase = Purchase::query().first_or_fail().await?;
    update!(purchase { book_id: Some(book.id) }).await?;
    let file = format!("/stories/the-lighthouse/books/{}/file", book.id);
    let _http = stripe();
    let mail = mail::fake();

    opens(&app, &reader, &chapters[0], "stories/chapters/Show").await;
    opens(&app, &reader, &chapters[1], "stories/chapters/Locked").await;
    app.get(&file).acting_as(&reader).await.assert_ok();

    report(&app, "refund.created", refund("re_part", "pi_buy", 200, "succeeded")).await;

    app.get(&file).acting_as(&reader).await.assert_ok();

    report(&app, "refund.created", refund("re_rest", "pi_buy", 1000, "succeeded")).await;

    opens(&app, &reader, &chapters[0], "stories/chapters/Locked").await;
    app.get(&file).acting_as(&reader).await.assert_forbidden();
    app.get("/books")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .has_count("books", 0);

    mail.assert_queued_where::<PaymentRefunded>(|queued| {
        queued.subject() == "Your refund of EUR 10.00 from Ada Quill"
            && queued.html().is_some_and(|html| {
                html.contains("The Lighthouse, part one, book")
                    && html.contains(
                        "With the money back, the book is no longer yours to download, and its chapters are no longer yours to read.",
                    )
            })
    });

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn what_was_bought_stays_until_all_of_its_payment_is_given_back(app: Application) -> laravel::Result<()> {
    let (reader, chapters) = bought(false).await?;
    let _http = stripe();

    report(&app, "refund.created", refund("re_part", "pi_buy", 200, "succeeded")).await;

    opens(&app, &reader, &chapters[1], "stories/chapters/Show").await;

    report(&app, "refund.created", refund("re_rest", "pi_buy", 1000, "succeeded")).await;

    opens(&app, &reader, &chapters[1], "stories/chapters/Locked").await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_membership_ends_when_its_newest_payment_is_given_back(app: Application) -> laravel::Result<()> {
    let (reader, tier, mut membership) = member().await?;
    let http = stripe_with_a_membership(&reader, &tier);

    report(
        &app,
        "refund.created",
        refund("re_newest", "pi_newest", 500, "succeeded"),
    )
    .await;

    assert_eq!(ended_at_stripe(&http), 1);

    membership.refresh().await?;
    assert_eq!(membership.status, "canceled");
    assert!(membership.ended_at.is_some());
    assert!(reader.tier_with(tier.writer_id).await?.is_none());

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_membership_goes_on_when_an_earlier_payment_or_a_part_is_given_back(app: Application) -> laravel::Result<()> {
    let (reader, tier, mut membership) = member().await?;
    let http = stripe_with_a_membership(&reader, &tier);

    report(&app, "refund.created", refund("re_first", "pi_first", 500, "succeeded")).await;
    report(&app, "refund.created", refund("re_part", "pi_newest", 200, "succeeded")).await;

    assert_eq!(ended_at_stripe(&http), 0);
    app.assert_database_count("refunds", 2).await;

    membership.refresh().await?;
    assert_eq!(membership.status, "active");

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_membership_that_has_ended_is_left_alone(app: Application) -> laravel::Result<()> {
    let (reader, tier, mut membership) = member().await?;
    update!(membership { status: "canceled" }).await?;
    let http = stripe_with_a_membership(&reader, &tier);

    report(
        &app,
        "refund.created",
        refund("re_newest", "pi_newest", 500, "succeeded"),
    )
    .await;

    assert_eq!(ended_at_stripe(&http), 0);
    app.assert_database_count("refunds", 1).await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn someone_who_gave_without_an_account_hears_about_the_refund_by_email(app: Application) -> laravel::Result<()> {
    let payment = donation().await?;
    let donation = payment.donation().first_or_fail().await?;
    let _http = stripe();
    let mail = mail::fake();

    report(&app, "refund.created", refund("re_gift", "pi_gift", 750, "pending")).await;
    report(&app, "refund.updated", refund("re_gift", "pi_gift", 750, "succeeded")).await;

    mail.assert_queued_times::<PaymentRefunded>(1);
    mail.assert_queued_where::<PaymentRefunded>(|queued| {
        queued.has_to(&donation.email)
            && queued.subject() == "Your refund of EUR 7.50 from Ada Quill"
            && queued.html().is_some_and(|html| {
                html.contains("The EUR 7.50 you paid to Ada Quill on")
                    && html.contains("Donation to Ada Quill")
                    && html.contains("5 to 10 working days")
                    && !html.contains("With the money back")
                    && !html.contains("/payments")
            })
    });

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_buyer_hears_that_what_they_bought_is_no_longer_theirs(app: Application) -> laravel::Result<()> {
    let (reader, _) = bought(false).await?;
    let _http = stripe();
    let mail = mail::fake();

    report(&app, "refund.created", refund("re_part", "pi_buy", 200, "succeeded")).await;

    mail.assert_queued_where::<PaymentRefunded>(|queued| {
        queued.has_to(&reader.email)
            && queued.subject() == "Your refund of EUR 2.00 from Ada Quill"
            && queued.html().is_some_and(|html| {
                html.contains("EUR 2.00 of the EUR 12.00 you paid to Ada Quill on")
                    && html.contains("The Lighthouse, chapter")
                    && !html.contains("With the money back")
                    && html.contains("/payments\"")
            })
    });

    report(&app, "refund.created", refund("re_rest", "pi_buy", 1000, "succeeded")).await;

    mail.assert_queued_times::<PaymentRefunded>(2);
    mail.assert_queued_where::<PaymentRefunded>(|queued| {
        queued.subject() == "Your refund of EUR 10.00 from Ada Quill"
            && queued
                .html()
                .is_some_and(|html| html.contains("With the money back, what you bought is no longer yours to read."))
    });

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_member_hears_that_the_membership_ended_with_the_refund(app: Application) -> laravel::Result<()> {
    let (reader, tier, _) = member().await?;
    let _http = stripe_with_a_membership(&reader, &tier);
    let mail = mail::fake();

    report(&app, "refund.created", refund("re_first", "pi_first", 500, "succeeded")).await;

    mail.assert_queued_where::<PaymentRefunded>(|queued| {
        queued.has_to(&reader.email)
            && queued.html().is_some_and(|html| {
                html.contains("Membership of Ada Quill, tier Patron") && !html.contains("With the money back")
            })
    });

    report(
        &app,
        "refund.created",
        refund("re_newest", "pi_newest", 500, "succeeded"),
    )
    .await;

    mail.assert_queued_times::<PaymentRefunded>(2);
    mail.assert_queued_where::<PaymentRefunded>(|queued| {
        queued
            .html()
            .is_some_and(|html| html.contains("With the money back, your membership of Ada Quill has ended."))
    });
    // The email about the refund says it, so there is no second one about the membership.
    mail.assert_queued_times::<MembershipOver>(0);

    Ok(())
}

/// A contribution of 7.50 to the goals of The Lighthouse by someone without an account. 5.00 of it
/// brought the first goal to its amount, and the other 2.50 counts for the second goal.
/// Stripe knows its payment as `pi_goal`.
async fn contribution() -> laravel::Result<(Contribution, Goal, Goal)> {
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let story = create!(Story::factory() { writer: &writer, title: "The Lighthouse" }).await?;
    let reached = create!(Goal::factory() {
        story: &story,
        position: 1,
        target: 500_u32,
        currency: "eur",
        funded_at: Some(laravel::now().timestamp()),
    })
    .await?;
    let collecting = create!(Goal::factory() { story: &story, position: 2, currency: "eur" }).await?;
    let contribution = create!(Contribution::factory() { story: &story, currency: "eur" }).await?;

    for (goal, amount) in [(&reached, 500_u32), (&collecting, 250_u32)] {
        create!(Share {
            contribution_id: contribution.id,
            goal_id: goal.id,
            amount: amount,
        })
        .await?;
    }

    create!(Payment {
        writer_id: writer.id,
        contribution_id: Some(contribution.id),
        amount: 750_u32,
        currency: "eur",
        stripe_payment_intent_id: Some("pi_goal".to_string()),
        paid_at: laravel::now().minus(2.days()).timestamp(),
        ..
    })
    .await?;

    Ok((contribution, reached, collecting))
}

#[laravel::test(app = taking_payments)]
async fn a_contribution_stops_counting_when_all_of_its_payment_is_given_back(app: Application) -> laravel::Result<()> {
    let (_, mut reached, collecting) = contribution().await?;
    let _http = stripe();

    report(&app, "refund.created", refund("re_part", "pi_goal", 300, "succeeded")).await;

    assert_eq!(collecting.collected().await?, 250);

    report(&app, "refund.created", refund("re_rest", "pi_goal", 450, "succeeded")).await;

    assert_eq!(collecting.collected().await?, 0);
    assert_eq!(reached.collected().await?, 0);
    app.assert_database_empty("contribution_shares").await;

    // A goal that was reached with the money stays reached.
    reached.refresh().await?;
    assert!(reached.funded_at.is_some());

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn money_that_waited_for_a_goal_is_gone_with_the_refund(app: Application) -> laravel::Result<()> {
    let (mut contribution, _, _) = contribution().await?;
    update!(contribution { waiting: 400_u32 }).await?;
    let story = contribution.story().first_or_fail().await?;
    let _http = stripe();

    report(&app, "refund.created", refund("re_goal", "pi_goal", 750, "succeeded")).await;

    let next = create!(Goal::factory() { story: &story, position: 3, currency: "eur" }).await?;
    story.fill_goals().await?;

    assert_eq!(next.collected().await?, 0);
    app.assert_database_has("contributions", json!({ "id": contribution.id, "waiting": 0 }))
        .await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn someone_who_gave_for_a_goal_without_an_account_hears_about_the_refund(
    app: Application,
) -> laravel::Result<()> {
    let (contribution, _, _) = contribution().await?;
    let _http = stripe();
    let mail = mail::fake();

    report(&app, "refund.created", refund("re_goal", "pi_goal", 750, "succeeded")).await;

    mail.assert_queued_where::<PaymentRefunded>(|queued| {
        queued.has_to(&contribution.email)
            && queued.subject() == "Your refund of EUR 7.50 from Ada Quill"
            && queued.html().is_some_and(|html| {
                html.contains("Chapter goals of The Lighthouse")
                    && html.contains("With the money back, it no longer counts for the chapter goals of the story.")
                    && !html.contains("/payments")
            })
    });

    Ok(())
}
