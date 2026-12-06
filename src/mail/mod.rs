use laravel::mail::Mailable;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::url;
use serde::Serialize;

use crate::http::handlers::{payment_method, payments, points, receipts, stories, support, writers, writing};
use crate::models::{
    ChapterLine, Contribution, Donation, Ending, Membership, Payment, PointEntry, Purchase, Refund, Story, User, Writer,
};
use crate::support::money;

pub mod smtp;

/// Tells a follower of a story which chapters have come out.
#[derive(Mailable)]
#[mail(subject = "{subject}")]
pub struct NewChapters {
    pub subject: String,
    pub story: String,
    pub writer: String,
    pub chapters: Vec<ChapterLink>,
    pub unfollow_url: String,
}

#[derive(Serialize)]
pub struct ChapterLink {
    pub title: String,
    pub url: String,
}

impl NewChapters {
    pub fn new(story: &Story, writer: &Writer, chapters: &[ChapterLine], follower: &User) -> laravel::Result<Self> {
        let subject = match chapters {
            [chapter] => format!("New chapter of {}: {}", story.title, chapter.title),
            _ => format!("{} new chapters of {}", chapters.len(), story.title),
        };

        Ok(Self {
            subject,
            story: story.title.clone(),
            writer: writer.pen_name.clone(),
            chapters: chapters
                .iter()
                .map(|chapter| {
                    Ok(ChapterLink {
                        title: chapter.title.clone(),
                        url: url::route(stories::chapters::show, (story, chapter.id))?,
                    })
                })
                .collect::<laravel::Result<_>>()?,
            unfollow_url: url::signed_route(stories::followers::show, (story, follower))?,
        })
    }
}

/// Tells someone that their payment came through: for a month of a membership, as a donation,
/// for a chapter, a story or a book they bought, or for the chapter goals of a story.
#[derive(Mailable)]
#[mail(subject = "Your receipt for {amount} to {writer}")]
pub struct PaymentReceipt {
    pub amount: String,
    pub writer: String,
    /// A sentence that says what the payment was for.
    pub summary: String,
    /// What was paid for, as a line next to the amount.
    pub line: String,
    pub paid_at: Timestamp,
    /// The number Stripe prints on the invoice and the receipt.
    pub number: Option<String>,
    /// A signed link, because someone who gave without an account cannot log in.
    pub receipt_url: String,
    /// Where to read what was bought, or the story that was given to.
    pub read_url: Option<String>,
    /// The page of the book that was bought, where its file is.
    pub download_url: Option<String>,
    /// Only for someone with an account.
    pub payments_url: Option<String>,
}

impl PaymentReceipt {
    pub async fn new(payment: &Payment) -> laravel::Result<Self> {
        let writer = payment.writer().first_or_fail().await?.pen_name;
        let paid_for = PaidFor::of(payment, &writer).await?;

        Ok(Self {
            amount: money::display(payment.amount, &payment.currency),
            writer,
            summary: paid_for.summary,
            line: paid_for.line,
            paid_at: payment.paid_at,
            number: payment.number.clone(),
            receipt_url: url::signed_route(receipts::show, payment)?,
            read_url: paid_for.read_url,
            download_url: paid_for.download_url,
            payments_url: payments_url_for(payment)?,
        })
    }
}

/// The page with someone's payments, which only someone with an account has.
fn payments_url_for(payment: &Payment) -> laravel::Result<Option<String>> {
    match payment.user_id {
        Some(_) => Ok(Some(route!(payments::index)?)),
        None => Ok(None),
    }
}

/// What a payment was for, in the words of the emails about it.
struct PaidFor {
    /// A sentence that says the payment came through.
    summary: String,
    /// What was paid for, as a line next to the amount.
    line: String,
    /// Where to read what was bought, or the story that was given to.
    read_url: Option<String>,
    /// The page of the book that was bought, where its file is.
    download_url: Option<String>,
    /// What the buyer no longer has when all of the money went back.
    loss: Option<&'static str>,
}

impl PaidFor {
    async fn of(payment: &Payment, writer: &str) -> laravel::Result<Self> {
        if let Some(purchase) = payment.purchase_id {
            let purchase = Purchase::query()
                .with((Purchase::story, Purchase::chapter, Purchase::book))
                .find_or_fail(purchase)
                .await?;
            let story: &Story = &purchase.story;
            let loss = Some("With the money back, what you bought is no longer yours to read.");

            if let Some(book) = purchase.book.as_ref() {
                return Ok(Self {
                    summary: format!(
                        "Your payment for the book {} came through. Download it whenever you like. Its chapters are yours to read on the site as well.",
                        book.title
                    ),
                    line: format!("{}, book", book.title),
                    read_url: None,
                    download_url: Some(route!(stories::books::show, story, book)?),
                    loss: Some(
                        "With the money back, the book is no longer yours to download, and its chapters are no longer yours to read.",
                    ),
                });
            }

            return Ok(match purchase.chapter.as_ref() {
                Some(chapter) => Self {
                    summary: format!(
                        "Your payment for the chapter {} of {} came through. It is yours to read for good.",
                        chapter.title, story.title
                    ),
                    line: format!("{}, chapter {}", story.title, chapter.title),
                    read_url: Some(route!(stories::chapters::show, story, chapter)?),
                    download_url: None,
                    loss,
                },
                None => Self {
                    summary: format!(
                        "Your payment for {} came through. Every chapter opens to you as soon as it is out.",
                        story.title
                    ),
                    line: format!("{}, the whole story", story.title),
                    read_url: Some(route!(stories::show, story)?),
                    download_url: None,
                    loss,
                },
            });
        }

        if let Some(contribution) = payment.contribution_id {
            let contribution = Contribution::query()
                .with(Contribution::story)
                .find_or_fail(contribution)
                .await?;
            let story: &Story = &contribution.story;

            return Ok(Self {
                summary: format!(
                    "Your contribution to the chapter goals of {} came through.",
                    story.title
                ),
                line: format!("Chapter goals of {}", story.title),
                read_url: Some(route!(stories::show, story)?),
                download_url: None,
                loss: Some("With the money back, it no longer counts for the chapter goals of the story."),
            });
        }

        if let Some(membership) = payment.membership_id {
            // The tier the reader has with the writer when the email is written.
            let membership = Membership::query()
                .with(Membership::tier)
                .find_or_fail(membership)
                .await?;

            return Ok(Self {
                summary: format!("Your payment for your membership of {writer} came through."),
                line: format!("Membership of {writer}, tier {}", membership.tier.name),
                read_url: None,
                download_url: None,
                loss: None,
            });
        }

        Ok(Self {
            summary: format!("Your donation to {writer} came through."),
            line: format!("Donation to {writer}"),
            read_url: None,
            download_url: None,
            loss: None,
        })
    }
}

/// Tells someone that a payment of theirs, or a part of it, is given back.
#[derive(Mailable)]
#[mail(subject = "Your refund of {amount} from {writer}")]
pub struct PaymentRefunded {
    /// What went back with this refund.
    pub amount: String,
    pub writer: String,
    /// What was paid at the time.
    pub paid: String,
    pub paid_at: Timestamp,
    /// Whether this refund is less than what was paid.
    pub partly: bool,
    /// What was paid for, as a line next to the amount.
    pub line: String,
    pub refunded_at: Timestamp,
    /// Why the money goes back, when the site knows.
    pub why: Option<String>,
    /// What the person who paid no longer has now that all of the money went back.
    pub loss: Option<String>,
    /// Only for someone with an account.
    pub payments_url: Option<String>,
}

impl PaymentRefunded {
    pub async fn new(refund: &Refund, payment: &Payment) -> laravel::Result<Self> {
        let writer = payment.writer().first_or_fail().await?.pen_name;
        let paid_for = PaidFor::of(payment, &writer).await?;
        let all_went_back = payment.refunded().await? >= payment.amount;
        let why = refund.goal().first().await?.map(|goal| {
            format!(
                "{writer} cancelled the chapter goal {}, so what you gave for it comes back.",
                goal.title
            )
        });

        let loss = if !all_went_back {
            None
        } else if let Some(loss) = paid_for.loss {
            Some(loss.to_string())
        } else if let Some(membership) = payment.membership().first().await?
            && !membership.runs()
            && membership
                .newest_payment()
                .await?
                .is_some_and(|newest| newest.id == payment.id)
        {
            Some(format!("With the money back, your membership of {writer} has ended."))
        } else {
            None
        };

        Ok(Self {
            amount: money::display(refund.amount, &refund.currency),
            writer,
            paid: money::display(payment.amount, &payment.currency),
            paid_at: payment.paid_at,
            partly: refund.amount < payment.amount,
            line: paid_for.line,
            refunded_at: refund.refunded_at,
            why,
            loss,
            payments_url: payments_url_for(payment)?,
        })
    }
}

/// Tells a reader that the payment for a membership failed and what they can do about it.
#[derive(Mailable)]
#[mail(subject = "Your payment to {writer} did not come through")]
pub struct PaymentFailed {
    pub amount: String,
    pub writer: String,
    pub tier: String,
    pub payment_method_url: String,
    pub support_url: String,
}

impl PaymentFailed {
    /// The membership has to come with its tier and the writer of that tier.
    pub fn new(membership: &Membership) -> laravel::Result<Self> {
        Ok(Self {
            amount: money::display(membership.price, &membership.currency),
            writer: membership.tier.writer.pen_name.clone(),
            tier: membership.tier.name.clone(),
            payment_method_url: route!(payment_method::edit)?,
            support_url: route!(support::index)?,
        })
    }
}

/// Tells a reader that their membership came to an end, and why.
#[derive(Mailable)]
#[mail(subject = "Your membership of {writer} has ended")]
pub struct MembershipOver {
    pub writer: String,
    pub tier: String,
    pub why: String,
    pub writer_url: String,
    pub payments_url: String,
}

impl MembershipOver {
    /// The membership has to come with its tier and the writer of that tier.
    pub fn new(membership: &Membership, ending: Ending) -> laravel::Result<Self> {
        let writer: &Writer = &membership.tier.writer;
        let name = &writer.pen_name;

        Ok(Self {
            writer: name.clone(),
            tier: membership.tier.name.clone(),
            why: match ending {
                Ending::PaymentsFailed => {
                    format!("The payment for your membership of {name} kept failing, so the membership has ended.")
                }
                Ending::Stopped => {
                    format!("You stopped your membership of {name}, and the time you paid for is over now.")
                }
                Ending::Other => format!("Your membership of {name} has ended."),
            },
            writer_url: route!(writers::show, writer)?,
            payments_url: route!(payments::index)?,
        })
    }
}

/// Tells a writer that someone gave them a donation, with the message the giver left.
#[derive(Mailable)]
#[mail(subject = "You received a donation of {amount}")]
pub struct DonationArrived {
    pub amount: String,
    /// Empty when the giver left no name.
    pub name: Option<String>,
    pub message: Option<String>,
    pub donations_url: String,
}

impl DonationArrived {
    pub fn new(donation: &Donation, payment: &Payment) -> laravel::Result<Self> {
        Ok(Self {
            amount: money::display(payment.amount, &payment.currency),
            name: donation.name.clone(),
            message: donation.message.clone(),
            donations_url: route!(writing::donations::index)?,
        })
    }
}

/// Tells a reader that the points they put into a goal are theirs again, because the goal was cancelled.
#[derive(Mailable)]
#[mail(subject = "Your points for a chapter goal of {writer} are back")]
pub struct PointsCameBack {
    /// How many points came back, in words such as `5 points`.
    pub points: String,
    /// Whether it is one point, for the words around it.
    pub single: bool,
    pub writer: String,
    pub goal: String,
    pub story: String,
    pub use_before: Timestamp,
    pub points_url: String,
}

impl PointsCameBack {
    /// For points that came back from a goal.
    pub async fn new(returned: &PointEntry) -> laravel::Result<Self> {
        let goal = returned.goal().first_or_fail().await?;
        let story = goal.story().first_or_fail().await?;
        let writer = returned.writer().first_or_fail().await?;
        let single = returned.amount == 1;

        Ok(Self {
            points: if single {
                "1 point".to_string()
            } else {
                format!("{} points", returned.amount)
            },
            single,
            writer: writer.pen_name,
            goal: goal.title,
            story: story.title,
            use_before: returned.expires_at.unwrap_or(returned.created_at),
            points_url: route!(points::index)?,
        })
    }
}
