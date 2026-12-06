use laravel::prelude::*;
use laravel::time::Timestamp;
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
}
