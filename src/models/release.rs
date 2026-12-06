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

/// What keeps a reader from opening a chapter that is out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Lock {
    /// It opens at this moment.
    Until(Timestamp),
    /// It opens when this many more chapters are out.
    ChaptersToGo(u32),
}

impl ReleaseMode {
    /// What keeps a reader who stays `wait` days or chapters behind from
    /// opening a chapter. `place` counts back from the newest chapter that
    /// is out, which has place 1.
    pub fn lock(self, wait: u32, published_at: Option<Timestamp>, place: usize) -> Option<Lock> {
        match self {
            Self::Open => None,
            Self::ByDays => {
                let opens_at = published_at?.plus(i64::from(wait).days());

                opens_at.is_future().then_some(Lock::Until(opens_at))
            }
            Self::ByChapters => (wait as usize)
                .checked_sub(place)
                .map(|short| Lock::ChaptersToGo(short as u32 + 1)),
        }
    }
}

/// How far a tier stays behind the newest chapter of a story.
#[derive(db::FromRow)]
pub struct TierWait {
    pub id: u64,
    pub name: String,
    pub wait: Option<u32>,
}

/// A chapter in the list of a story, with what keeps the reader from opening it.
#[derive(Serialize)]
pub struct ListedChapter {
    #[serde(flatten)]
    pub line: ChapterLine,
    pub lock: Option<Lock>,
}
