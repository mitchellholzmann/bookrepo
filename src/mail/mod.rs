use laravel::mail::Mailable;
use laravel::url;
use serde::Serialize;

use crate::http::handlers::stories;
use crate::models::{ChapterLine, Story, User, Writer};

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
