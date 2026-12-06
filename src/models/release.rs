use laravel::db;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::ChapterLine;

/// How the chapters of a story open to readers after they come out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseMode {
    /// Every chapter that is out is open to everyone.
    #[default]
    Open,
    /// A chapter opens a number of days after it came out.
    ByDays,
    /// The newest chapters stay closed. Each new chapter opens the oldest closed one.
    ByChapters,
}

/// Readers who get the chapters of a story at the same moments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Audience {
    /// The writer and admins, who read everything that is out.
    Everything,
    /// Readers with the same tier, who stay `wait` days or chapters behind.
    /// Readers without a tier have level 0.
    Readers { wait: u32, level: i32 },
}

/// What keeps a reader from opening a chapter that is out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Lock {
    /// It opens at this moment.
    Until(Timestamp),
    /// It opens when this many more chapters are out.
    ChaptersToGo(u32),
    /// It is kept for readers with this tier or a higher one.
    Tier(String),
}

impl Lock {
    /// A chapter that only waits can be bought. One that is kept for a tier cannot.
    pub fn is_for_sale(&self) -> bool {
        !matches!(self, Self::Tier(_))
    }
}

impl ReleaseMode {
    /// What keeps an audience from opening each of the chapters that are out, given in reading order.
    pub fn locks(self, audience: Audience, chapters: &[ChapterLine]) -> Vec<Option<Lock>> {
        let Audience::Readers { wait, level } = audience else {
            return vec![None; chapters.len()];
        };

        // Chapters with a rule of their own are left out of the count of newest chapters.
        let mut place = chapters.iter().filter(|chapter| chapter.follows_story()).count();

        chapters
            .iter()
            .map(|chapter| {
                if let Some(minimum) = chapter.minimum_level {
                    return (level < minimum).then(|| Lock::Tier(chapter.minimum_tier.clone().unwrap_or_default()));
                }
                if chapter.always_open {
                    return None;
                }

                // Counted back from the newest chapter, which has place 1.
                let behind = place;
                place -= 1;

                match self {
                    Self::Open => None,
                    Self::ByDays => {
                        let opens_at = chapter.published_at?.plus(i64::from(wait).days());

                        opens_at.is_future().then_some(Lock::Until(opens_at))
                    }
                    Self::ByChapters => (wait as usize)
                        .checked_sub(behind)
                        .map(|short| Lock::ChaptersToGo(short as u32 + 1)),
                }
            })
            .collect()
    }

    /// When each of the chapters that are out, given in reading order, opened
    /// to an audience. A chapter that is still closed to it has no moment.
    pub fn openings(self, audience: Audience, chapters: &[ChapterLine]) -> Vec<Option<Timestamp>> {
        let Audience::Readers { wait, level } = audience else {
            return chapters.iter().map(|chapter| chapter.published_at).collect();
        };

        // The moments at which the story got its first chapter, its second, and so on.
        let mut came_out: Vec<_> = chapters
            .iter()
            .filter(|chapter| chapter.follows_story())
            .filter_map(|chapter| chapter.published_at)
            .collect();
        came_out.sort_unstable();

        let mut index = 0;

        chapters
            .iter()
            .map(|chapter| {
                let published_at = chapter.published_at?;

                if let Some(minimum) = chapter.minimum_level {
                    return (level >= minimum).then_some(published_at);
                }
                if chapter.always_open {
                    return Some(published_at);
                }

                index += 1;

                match self {
                    Self::Open => Some(published_at),
                    Self::ByDays => Some(published_at.plus(i64::from(wait).days())).filter(|opening| opening.is_past()),
                    // The chapter opened when enough chapters were out to leave it behind.
                    Self::ByChapters => came_out
                        .get(index - 1 + wait as usize)
                        .map(|enough| published_at.max(*enough)),
                }
            })
            .collect()
    }
}

/// How far a tier stays behind the newest chapter of a story.
#[derive(db::FromRow)]
pub struct TierWait {
    pub id: u64,
    pub name: String,
    pub level: i32,
    pub wait: Option<u32>,
}

impl TierWait {
    pub fn audience(&self) -> Audience {
        Audience::Readers {
            wait: self.wait.unwrap_or_default(),
            level: self.level,
        }
    }
}

/// A chapter in the list of a story, with what keeps the reader from opening it.
#[derive(Serialize)]
pub struct ListedChapter {
    #[serde(flatten)]
    pub line: ChapterLine,
    pub lock: Option<Lock>,
}
