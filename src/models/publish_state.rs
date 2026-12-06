use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PublishState {
    #[default]
    Draft,
    Scheduled,
    Published,
}

impl PublishState {
    pub fn of(published_at: Option<Timestamp>) -> Self {
        match published_at {
            None => Self::Draft,
            Some(at) if at.is_future() => Self::Scheduled,
            Some(_) => Self::Published,
        }
    }

    /// The moment to store when a writer picks this state: `chosen` is the time they picked for
    /// a scheduled piece, `current` the moment stored so far. A piece that is already out keeps
    /// the moment it came out.
    pub fn moment(self, chosen: Option<Timestamp>, current: Option<Timestamp>) -> laravel::Result<Option<Timestamp>> {
        match (self, chosen) {
            (Self::Draft, _) => Ok(None),
            (Self::Published, _) => Ok(current
                .filter(Dates::is_past)
                .or_else(|| Some(laravel::now().timestamp()))),
            (Self::Scheduled, Some(at)) if at.is_future() => Ok(Some(at)),
            (Self::Scheduled, _) => {
                let mut errors = InvalidInput::new();
                errors.add("publish_at", "Pick a time that is still to come.");

                Err(errors.into())
            }
        }
    }
}
