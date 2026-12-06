use app::mail::MembershipOver;
use app::models::{Membership, Tier, User, Writer};
use app::support::stripe::Subscription;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

const DAY: i64 = 86_400;

/// A reader and the tier Patron of Ada Quill.
async fn reader_and_tier() -> laravel::Result<(User, Tier)> {
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let tier = create!(Tier::factory() { writer: &writer, name: "Patron" }).await?;

    Ok((User::factory().create().await?, tier))
}

/// What Stripe says about the subscription of the reader.
struct Report<'a> {
    status: &'a str,
    /// The reader stopped, and the subscription ends or ended with the paid month.
    stopping: bool,
    /// Why Stripe ended the subscription, when it says so.
    reason: Option<&'a str>,
}

impl Report<'_> {
    fn running() -> Self {
        Report {
            status: "active",
            stopping: false,
            reason: None,
        }
    }

    async fn arrives(self, reader: &User, tier: &Tier) -> laravel::Result<Option<Membership>> {
        let start = laravel::now().timestamp().as_second() - 30 * DAY;
        let over = matches!(self.status, "canceled" | "incomplete_expired");
        let subscription = json!({
            "id": "sub_test",
            "status": self.status,
            "cancel_at_period_end": self.stopping,
            "cancellation_details": { "comment": null, "feedback": null, "reason": self.reason },
            "ended_at": if over { json!(start + 30 * DAY) } else { json!(null) },
            "metadata": { "user_id": reader.id.to_string(), "tier_id": tier.id.to_string() },
            "items": { "data": [{
                "id": "si_test",
                "current_period_start": start,
                "current_period_end": start + 30 * DAY,
                "price": { "unit_amount": 750, "currency": "eur" },
            }] },
        });

        Membership::sync(&serde_json::from_value::<Subscription>(subscription)?).await
    }
}

#[laravel::test]
async fn a_reader_is_told_once_that_a_membership_ended_because_the_payment_kept_failing(
    _app: Application,
) -> laravel::Result<()> {
    let (reader, tier) = reader_and_tier().await?;
    let mail = mail::fake();
    let gave_up = || Report {
        status: "canceled",
        stopping: false,
        reason: Some("payment_failed"),
    };

    Report::running().arrives(&reader, &tier).await?;
    Report {
        status: "past_due",
        ..Report::running()
    }
    .arrives(&reader, &tier)
    .await?;

    mail.assert_queued_times::<MembershipOver>(0);

    gave_up().arrives(&reader, &tier).await?;

    mail.assert_queued_times::<MembershipOver>(1);
    mail.assert_queued_where::<MembershipOver>(|queued| {
        queued.has_to(&reader.email)
            && queued.subject() == "Your membership of Ada Quill has ended"
            && queued.html().is_some_and(|html| {
                html.contains("The payment for your membership of Ada Quill kept failing")
                    && html.contains("You no longer have the tier Patron")
                    && html.contains("/writers/ada-quill")
                    && html.contains("/payments")
            })
    });

    // Stripe reports the ended subscription once more.
    gave_up().arrives(&reader, &tier).await?;

    mail.assert_queued_times::<MembershipOver>(1);

    Ok(())
}

#[laravel::test]
async fn a_subscription_that_stripe_leaves_unpaid_counts_as_ended_by_failed_payments(
    _app: Application,
) -> laravel::Result<()> {
    let (reader, tier) = reader_and_tier().await?;
    let mail = mail::fake();

    Report {
        status: "past_due",
        ..Report::running()
    }
    .arrives(&reader, &tier)
    .await?;
    Report {
        status: "unpaid",
        ..Report::running()
    }
    .arrives(&reader, &tier)
    .await?;

    mail.assert_queued_where::<MembershipOver>(|queued| {
        queued
            .html()
            .is_some_and(|html| html.contains("kept failing, so the membership has ended"))
    });

    Ok(())
}

#[laravel::test]
async fn a_reader_who_stopped_is_told_when_the_paid_time_is_over(_app: Application) -> laravel::Result<()> {
    let (reader, tier) = reader_and_tier().await?;
    let mail = mail::fake();

    Report::running().arrives(&reader, &tier).await?;
    Report {
        status: "active",
        stopping: true,
        reason: Some("cancellation_requested"),
    }
    .arrives(&reader, &tier)
    .await?;

    mail.assert_queued_times::<MembershipOver>(0);

    Report {
        status: "canceled",
        stopping: true,
        reason: Some("cancellation_requested"),
    }
    .arrives(&reader, &tier)
    .await?;

    mail.assert_queued_times::<MembershipOver>(1);
    mail.assert_queued_where::<MembershipOver>(|queued| {
        queued.has_to(&reader.email)
            && queued.html().is_some_and(|html| {
                html.contains("You stopped your membership of Ada Quill, and the time you paid for is over now.")
            })
    });

    Ok(())
}

#[laravel::test]
async fn a_reader_is_told_when_someone_else_ended_the_membership(_app: Application) -> laravel::Result<()> {
    let (reader, tier) = reader_and_tier().await?;
    let mail = mail::fake();

    Report::running().arrives(&reader, &tier).await?;
    Report {
        status: "canceled",
        stopping: false,
        reason: Some("cancellation_requested"),
    }
    .arrives(&reader, &tier)
    .await?;

    mail.assert_queued_where::<MembershipOver>(|queued| {
        queued.html().is_some_and(|html| {
            html.contains("Your membership of Ada Quill has ended.")
                && !html.contains("kept failing")
                && !html.contains("You stopped")
        })
    });

    Ok(())
}

#[laravel::test]
async fn a_membership_that_never_ran_ends_without_a_word(_app: Application) -> laravel::Result<()> {
    let (reader, tier) = reader_and_tier().await?;
    let (first_seen_ended, other_tier) = reader_and_tier().await?;
    let mail = mail::fake();

    Report {
        status: "incomplete",
        ..Report::running()
    }
    .arrives(&reader, &tier)
    .await?;
    Report {
        status: "incomplete_expired",
        ..Report::running()
    }
    .arrives(&reader, &tier)
    .await?;
    Report {
        status: "canceled",
        stopping: false,
        reason: Some("payment_failed"),
    }
    .arrives(&first_seen_ended, &other_tier)
    .await?;

    mail.assert_nothing_sent();

    Ok(())
}
