use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use spatie_sluggable::{SlugOptions, slug_hooks};

use crate::models::User;

#[model(hooks)]
pub struct Writer {
    pub id: u64,
    pub user_id: u64,
    pub pen_name: String,
    pub slug: Option<String>,
    pub bio: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl Writer {
    // The slug is part of the address of the writer's page, so it stays the
    // same when the pen name changes.
    fn slug_options() -> SlugOptions<Self> {
        SlugOptions::create(Self::slug)
            .generate_slugs_from(Self::pen_name)
            .do_not_generate_slugs_on_update()
    }
}

slug_hooks!(Writer, Writer::slug_options());

#[factory(Writer)]
pub struct WriterFactory;

impl WriterFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Writer> {
        create!(Writer {
            user: User::factory(),
            pen_name: fake.name(),
            bio: fake.paragraph(),
        })
    }
}
