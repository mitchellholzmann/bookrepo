use laravel::mail::Mailable;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::url;
use serde::Serialize;

use crate::http::handlers::{payment_method, payments, receipts, stories, support, writing};
use crate::models::{ChapterLine, Donation, Membership, Payment, Purchase, Story, User, Writer};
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
/// or for a chapter or a story they bought.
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
    /// Where to read what was bought.
    pub read_url: Option<String>,
    /// Only for someone with an account.
    pub payments_url: Option<String>,
}

impl PaymentReceipt {
    pub async fn new(payment: &Payment) -> laravel::Result<Self> {
        let writer = payment.writer().first_or_fail().await?.pen_name;
        let mut read_url = None;

        let (summary, line) = if let Some(purchase) = payment.purchase_id {
            let purchase = Purchase::query()
                .with((Purchase::story, Purchase::chapter))
                .find_or_fail(purchase)
                .await?;
            let story: &Story = &purchase.story;

            match purchase.chapter.as_ref() {
                Some(chapter) => {
                    read_url = Some(route!(stories::chapters::show, story, chapter)?);

                    (
                        format!(
                            "Your payment for the chapter {} of {} came through. It is yours to read for good.",
                            chapter.title, story.title
                        ),
                        format!("{}, chapter {}", story.title, chapter.title),
                    )
                }
                None => {
                    read_url = Some(route!(stories::show, story)?);

                    (
                        format!(
                            "Your payment for {} came through. Every chapter opens to you as soon as it is out.",
                            story.title
                        ),
                        format!("{}, the whole story", story.title),
                    )
                }
            }
        } else if let Some(membership) = payment.membership_id {
            // The tier the reader has with the writer when the email is written.
            let membership = Membership::query()
                .with(Membership::tier)
                .find_or_fail(membership)
                .await?;

            (
                format!("Your payment for your membership of {writer} came through."),
                format!("Membership of {writer}, tier {}", membership.tier.name),
            )
        } else {
            (
                format!("Your donation to {writer} came through."),
                format!("Donation to {writer}"),
            )
        };

        Ok(Self {
            amount: money::display(payment.amount, &payment.currency),
            writer,
            summary,
            line,
            paid_at: payment.paid_at,
            number: payment.number.clone(),
            receipt_url: url::signed_route(receipts::show, payment)?,
            read_url,
            payments_url: match payment.user_id {
                Some(_) => Some(route!(payments::index)?),
                None => None,
            },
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
