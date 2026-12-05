use laravel::model::{BelongsTo, create, model};
use laravel::time::Timestamp;

use crate::models::Writer;

/// The settings of this site. There is one row, made the first time it is asked for.
#[model(table = "site_settings")]
pub struct SiteSettings {
    pub id: u64,
    pub primary_writer_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub primary_writer: BelongsTo<Option<Writer>>,
}

impl SiteSettings {
    pub async fn current() -> laravel::Result<Self> {
        match Self::query().order_by(Self::id).first().await? {
            Some(settings) => Ok(settings),
            None => create!(SiteSettings {}).await,
        }
    }
}
