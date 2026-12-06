use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{PublishState, Story};

#[model]
pub struct Chapter {
    pub id: u64,
    pub story_id: u64,
    pub position: i32,
    pub title: String,
    pub body: String,
    pub published_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub story: BelongsTo<Story>,
}

impl Chapter {
    pub fn publish_state(&self) -> PublishState {
        PublishState::of(self.published_at)
    }
}

#[factory(Chapter)]
pub struct ChapterFactory;

impl ChapterFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Chapter> {
        create!(Chapter {
            story: Story::factory(),
            position: 1,
            title: fake.sentence(),
            body: format!("<p>{}</p>", fake.paragraph()),
        })
    }
}
