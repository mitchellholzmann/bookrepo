use laravel::mail::Mailable;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::url;
use serde::Serialize;

use crate::http::handlers::{payments, stories};
use crate::models::{ChapterLine, Payment, Story, User, Writer};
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

/// Tells a reader that a payment for a membership came through.
#[derive(Mailable)]
#[mail(subject = "Your receipt for {amount} to {writer}")]
pub struct PaymentReceipt {
    pub amount: String,
    pub writer: String,
    /// The tier the reader has with the writer when the email is written.
    pub tier: String,
    pub paid_at: Timestamp,
    /// The number Stripe prints on the invoice and the receipt.
    pub number: Option<String>,
    pub receipt_url: String,
    pub payments_url: String,
}

impl PaymentReceipt {
    pub async fn new(payment: &Payment) -> laravel::Result<Self> {
        let writer = payment.writer().first_or_fail().await?;
        let tier = payment
            .membership()
            .first_or_fail()
            .await?
            .tier()
            .first_or_fail()
            .await?;

        Ok(Self {
            amount: money::display(payment.amount, &payment.currency),
            writer: writer.pen_name,
            tier: tier.name,
            paid_at: payment.paid_at,
            number: payment.number.clone(),
            receipt_url: route!(payments::receipt::show, payment)?,
            payments_url: route!(payments::index)?,
        })
    }
}
