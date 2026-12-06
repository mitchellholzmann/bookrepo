use app::models::{Chapter, Membership, Post, ReleaseMode, Story, Tier, User, Writer};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

fn taking_payments() -> Application {
    app::testing::configure()
        .with_envs([("STRIPE_KEY", "pk_test_example"), ("STRIPE_SECRET", "sk_test_example")])
        .create()
}

/// Ada Quill with three tiers: Friend, which is only given by hand, and Reader and Patron, which have a price.
async fn writer() -> laravel::Result<(Writer, [Tier; 3])> {
    let writer = create!(Writer::factory() { pen_name: "Ada Quill" }).await?;
    let friend = create!(Tier::factory() { writer: &writer, name: "Friend", level: 1 }).await?;
    let reader = create!(Tier::factory() {
        writer: &writer,
        name: "Reader",
        level: 2,
        price: Some(300_u32),
        currency: Some("usd".to_string()),
    })
    .await?;
    let patron = create!(Tier::factory() {
        writer: &writer,
        name: "Patron",
        level: 3,
        price: Some(800_u32),
        currency: Some("usd".to_string()),
    })
    .await?;

    Ok((writer, [friend, reader, patron]))
}

/// A story of a writer that opens a chapter a month after it came out, and its one chapter, out since yesterday.
async fn story(writer: &Writer) -> laravel::Result<(Story, Chapter)> {
    let story = create!(Story::factory() {
        writer: writer,
        title: "The Lighthouse",
        release_mode: ReleaseMode::ByDays,
        public_wait: 30u32,
    })
    .await?;
    let chapter = create!(Chapter::factory() {
        story: &story,
        published_at: Some(laravel::now().minus(1.day()).timestamp()),
    })
    .await?;

    Ok((story, chapter))
}

/// A post of a writer that is out and kept for a tier.
async fn post_for(writer: &Writer, tier: &Tier) -> laravel::Result<Post> {
    create!(Post::factory() {
        writer: writer,
        title: "Behind the scenes",
        published_at: Some(laravel::now().minus(1.day()).timestamp()),
        minimum_tier_id: Some(tier.id),
    })
    .await
}

#[laravel::test(app = taking_payments)]
async fn a_chapter_that_waits_offers_the_lowest_tier_with_a_price_that_reads_it_now(
    app: Application,
) -> laravel::Result<()> {
    let (writer, [friend, reader, patron]) = writer().await?;
    let (story, chapter) = story(&writer).await?;
    story
        .set_tier_waits(&[(friend.id, 0), (reader.id, 0), (patron.id, 0)])
        .await?;

    app.get(format!("/stories/the-lighthouse/chapters/{}", chapter.id))
        .await
        .assert_inertia()
        .component("stories/chapters/Locked")
        .equals("open_to", "Friend")
        .equals("tier_offer.id", reader.id)
        .equals("tier_offer.name", "Reader")
        .equals("tier_offer.price", 300)
        .equals("tier_offer.currency", "usd")
        .equals("tier_offer.membership", json!(null));

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_chapter_no_tier_reads_sooner_offers_none(app: Application) -> laravel::Result<()> {
    let (writer, _) = writer().await?;
    let (_, chapter) = story(&writer).await?;

    app.get(format!("/stories/the-lighthouse/chapters/{}", chapter.id))
        .await
        .assert_inertia()
        .component("stories/chapters/Locked")
        .equals("open_to", json!(null))
        .equals("tier_offer", json!(null));

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_chapter_kept_for_a_tier_offers_that_tier(app: Application) -> laravel::Result<()> {
    let (writer, [_, _, patron]) = writer().await?;
    let (_, mut chapter) = story(&writer).await?;
    update!(chapter {
        minimum_tier_id: Some(patron.id)
    })
    .await?;
    let someone = User::factory().create().await?;

    app.get(format!("/stories/the-lighthouse/chapters/{}", chapter.id))
        .acting_as(&someone)
        .await
        .assert_inertia()
        .component("stories/chapters/Locked")
        .equals("lock.tier", "Patron")
        .equals("tier_offer.id", patron.id)
        .equals("tier_offer.price", 800)
        .equals("tier_offer.membership", json!(null));

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_post_kept_for_a_tier_offers_the_lowest_tier_with_a_price_that_reads_it(
    app: Application,
) -> laravel::Result<()> {
    let (writer, [friend, reader, _]) = writer().await?;
    post_for(&writer, &friend).await?;

    app.get("/blog/behind-the-scenes")
        .await
        .assert_inertia()
        .component("posts/Locked")
        .equals("tier", "Friend")
        .equals("tier_offer.id", reader.id)
        .equals("tier_offer.name", "Reader")
        .equals("tier_offer.price", 300);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_member_with_a_lower_tier_is_offered_a_change_of_their_membership(app: Application) -> laravel::Result<()> {
    let (writer, [_, reader, patron]) = writer().await?;
    post_for(&writer, &patron).await?;
    let member = User::factory().create().await?;
    let mut membership = create!(Membership::factory() { user: &member, tier: &reader }).await?;
    let ended = User::factory().create().await?;
    create!(Membership::factory() { user: &ended, tier: &reader, status: "canceled" }).await?;

    app.get("/blog/behind-the-scenes")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("tier_offer.id", patron.id)
        .equals("tier_offer.membership.id", membership.id)
        .equals("tier_offer.membership.can_change", true);

    update!(membership {
        cancel_at_period_end: true
    })
    .await?;

    app.get("/blog/behind-the-scenes")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("tier_offer.membership.id", membership.id)
        .equals("tier_offer.membership.can_change", false);
    app.get("/blog/behind-the-scenes")
        .acting_as(&ended)
        .await
        .assert_inertia()
        .equals("tier_offer.id", patron.id)
        .equals("tier_offer.membership", json!(null));

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn no_tier_is_offered_when_none_that_reads_it_has_a_price(app: Application) -> laravel::Result<()> {
    let (writer, _) = writer().await?;
    let inner_circle = create!(Tier::factory() { writer: &writer, name: "Inner circle", level: 4 }).await?;
    post_for(&writer, &inner_circle).await?;

    app.get("/blog/behind-the-scenes")
        .await
        .assert_inertia()
        .component("posts/Locked")
        .equals("tier", "Inner circle")
        .equals("tier_offer", json!(null));

    Ok(())
}

#[laravel::test]
async fn no_tier_is_offered_while_the_site_takes_no_payments(app: Application) -> laravel::Result<()> {
    let (writer, [_, reader, _]) = writer().await?;
    post_for(&writer, &reader).await?;
    let (_, mut chapter) = story(&writer).await?;
    update!(chapter {
        minimum_tier_id: Some(reader.id)
    })
    .await?;

    app.get("/blog/behind-the-scenes")
        .await
        .assert_inertia()
        .component("posts/Locked")
        .equals("tier_offer", json!(null));
    app.get(format!("/stories/the-lighthouse/chapters/{}", chapter.id))
        .await
        .assert_inertia()
        .component("stories/chapters/Locked")
        .equals("tier_offer", json!(null));

    Ok(())
}
