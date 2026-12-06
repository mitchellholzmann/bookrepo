use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::models::{Chapter, Post, Tier, TierPolicy, User};

#[laravel::input(fills = Tier)]
#[validate(authenticated)]
pub struct NewTier {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(max_length(500))]
    description: Option<String>,
}

#[laravel::input(fills = Tier)]
#[validate(authorize(TierPolicy::update, route("tier")))]
pub struct EditTier {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(max_length(500))]
    description: Option<String>,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let writer = user.writer().first_or_fail().await?;
    let tiers = writer.tiers().order_by(Tier::level).get().await?;

    head::merge(Head::new().title("Tiers"));

    Ok(inertia::render(
        "writing/tiers/Index",
        props! {
            tiers => tiers
                .iter()
                .map(|tier| json!({ "id": tier.id, "name": tier.name, "description": tier.description }))
                .collect::<Vec<_>>(),
        },
    ))
}

pub async fn create() -> Page {
    head::merge(Head::new().title("New tier"));

    inertia::render("writing/tiers/Create", props! {})
}

pub async fn store(Authenticated(user): Authenticated<User>, Valid(form): Valid<NewTier>) -> laravel::Result<Redirect> {
    let writer = user.writer().first_or_fail().await?;

    create!(writer.tiers() {
        name: form.name,
        description: form.description,
        level: writer.next_tier_level().await?,
    })
    .await?;

    Ok(redirect!(index).with("status", "Your tier is added."))
}

pub async fn edit(Authenticated(user): Authenticated<User>, tier: Tier) -> laravel::Result<Page> {
    user.authorize(TierPolicy::update, &tier).await?;

    head::merge(Head::new().title(&tier.name));

    Ok(inertia::render(
        "writing/tiers/Edit",
        props! {
            tier => json!({ "id": tier.id, "name": tier.name, "description": tier.description }),
            in_use => in_use(&tier).await?,
        },
    ))
}

pub async fn update(mut tier: Tier, Valid(form): Valid<EditTier>) -> laravel::Result<Redirect> {
    update!(tier { ..form }).await?;

    Ok(redirect!(index).with("status", "Your tier is saved."))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, tier: Tier) -> laravel::Result<Redirect> {
    user.authorize(TierPolicy::delete, &tier).await?;

    if in_use(&tier).await? {
        invalid!(tier => "This tier cannot be deleted while chapters or posts are kept for it.");
    }

    tier.delete().await?;

    Ok(redirect!(index).with("status", "Your tier is deleted."))
}

/// Whether something is kept for this tier. Without the tier it would open to everyone.
async fn in_use(tier: &Tier) -> laravel::Result<bool> {
    let chapters = Chapter::query().filter(Chapter::minimum_tier_id.eq(tier.id));
    let posts = Post::query().filter(Post::minimum_tier_id.eq(tier.id));

    Ok(chapters.exists().await? || posts.exists().await?)
}

/// The tiers of a writer to pick from in a form, from the lowest to the highest.
pub async fn options(writer_id: u64) -> laravel::Result<Vec<Value>> {
    let tiers = Tier::query()
        .filter(Tier::writer_id.eq(writer_id))
        .order_by(Tier::level)
        .get()
        .await?;

    Ok(tiers
        .iter()
        .map(|tier| json!({ "id": tier.id, "name": tier.name }))
        .collect())
}

/// The tiers of a writer to pick from in a form, from the lowest to the highest.
pub async fn options(writer_id: u64) -> laravel::Result<Vec<Value>> {
    let tiers = Tier::query()
        .filter(Tier::writer_id.eq(writer_id))
        .order_by(Tier::level)
        .get()
        .await?;

    Ok(tiers
        .iter()
        .map(|tier| json!({ "id": tier.id, "name": tier.name }))
        .collect())
}
