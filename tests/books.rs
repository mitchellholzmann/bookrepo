use app::models::{Book, Chapter, Role, Story, User, Writer};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::json;
use spatie_permission::HasRoles;

fn taking_payments() -> Application {
    app::testing::configure()
        .with_envs([
            ("STRIPE_KEY", "pk_test_example"),
            ("STRIPE_SECRET", "sk_test_example"),
            ("CURRENCY", "eur"),
        ])
        .create()
}

/// The Lighthouse of Ada Quill, with three chapters that are out and one that is not.
async fn story() -> laravel::Result<(User, Story, Vec<Chapter>)> {
    let user = User::factory().create().await?;
    user.assign_role(Role::Writer).await?;

    let writer = create!(Writer::factory() { user: &user, pen_name: "Ada Quill" }).await?;
    let story = create!(Story::factory() { writer: &writer, title: "The Lighthouse" }).await?;
    let mut chapters = Vec::new();

    for (position, title) in (1..).zip(["Arrival", "The lamp", "The storm"]) {
        chapters.push(
            create!(Chapter::factory() {
                story: &story,
                position: position,
                title: title,
                published_at: Some(laravel::now().timestamp()),
            })
            .await?,
        );
    }

    chapters.push(create!(Chapter::factory() { story: &story, position: 4, title: "Morning" }).await?);

    Ok((user, story, chapters))
}

fn page_of(book: &Book) -> String {
    format!("/stories/the-lighthouse/books/{}", book.id)
}

#[laravel::test(app = taking_payments)]
async fn anyone_sees_the_page_of_a_book_that_is_on_sale(app: Application) -> laravel::Result<()> {
    let (_, story, chapters) = story().await?;
    let book = create!(Book::factory() {
        story: &story,
        title: "The Lighthouse, part two",
        price: 450_u32,
        first_chapter_id: Some(chapters[1].id),
        on_sale: true,
    })
    .await?;

    app.get(page_of(&book))
        .await
        .assert_ok()
        .assert_inertia()
        .component("stories/books/Show")
        .equals("book.id", book.id)
        .equals("book.title", "The Lighthouse, part two")
        .equals("book.price", 450)
        .equals("book.cover_url", json!(null))
        .equals("story.title", "The Lighthouse")
        .equals("story.slug", "the-lighthouse")
        .equals("writer.pen_name", "Ada Quill")
        .equals("currency", "eur")
        .equals("for_sale", true)
        .equals("owned", false)
        .equals("download", false)
        .has_count("chapters", 2)
        .equals("chapters.0.id", chapters[1].id)
        .equals("chapters.0.title", "The lamp")
        .equals("chapters.1.title", "The storm");

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_book_shows_its_own_cover_or_else_the_one_of_its_story(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let (user, story, _) = story().await?;
    let book = create!(Book::factory() { story: &story, on_sale: true }).await?;

    app.post(format!("/writing/stories/{}/cover", story.id))
        .acting_as(&user)
        .attach("cover", Attachment::fake_image("front.png", 600, 900))
        .await
        .assert_redirect();

    let of_the_story = story.cover_url().await?.expect("the story has a cover");

    app.get(page_of(&book))
        .await
        .assert_inertia()
        .equals("book.cover_url", of_the_story.as_str());

    app.post(format!("/writing/stories/{}/books/{}/cover", story.id, book.id))
        .acting_as(&user)
        .attach("cover", Attachment::fake_image("front.png", 600, 900))
        .await
        .assert_redirect();

    let of_the_book = book.cover_url().await?.expect("the book has a cover");

    assert_ne!(of_the_book, of_the_story);

    app.get(page_of(&book))
        .await
        .assert_inertia()
        .equals("book.cover_url", of_the_book.as_str());

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn readers_do_not_see_a_book_that_cannot_be_bought_yet(app: Application) -> laravel::Result<()> {
    let (user, story, chapters) = story().await?;
    let reader = User::factory().create().await?;
    let other = User::factory().create().await?;
    other.assign_role(Role::Writer).await?;
    create!(Writer::factory() { user: &other }).await?;
    let admin = User::factory().create().await?;
    admin.assign_role(Role::Admin).await?;

    let not_on_sale = create!(Book::factory() { story: &story }).await?;
    let nothing_out = create!(Book::factory() {
        story: &story,
        first_chapter_id: Some(chapters[3].id),
        on_sale: true,
    })
    .await?;

    for book in [&not_on_sale, &nothing_out] {
        app.get(page_of(book)).await.assert_not_found();
        app.get(page_of(book)).acting_as(&reader).await.assert_not_found();
        app.get(page_of(book)).acting_as(&other).await.assert_not_found();

        for early in [&user, &admin] {
            app.get(page_of(book))
                .acting_as(early)
                .await
                .assert_ok()
                .assert_inertia()
                .component("stories/books/Show")
                .equals("for_sale", false);
        }
    }

    app.get(page_of(&nothing_out))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("chapters", 0);

    Ok(())
}

#[laravel::test]
async fn readers_do_not_see_books_while_the_site_takes_no_payments(app: Application) -> laravel::Result<()> {
    let (user, story, _) = story().await?;
    let book = create!(Book::factory() { story: &story, on_sale: true }).await?;

    app.get(page_of(&book)).await.assert_not_found();
    app.get(page_of(&book))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("for_sale", false);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_book_is_only_found_with_its_own_story(app: Application) -> laravel::Result<()> {
    let (_, _, _) = story().await?;
    let other = create!(Story::factory() { title: "Another story" }).await?;
    create!(Chapter::factory() { story: &other, published_at: Some(laravel::now().timestamp()) }).await?;
    let book = create!(Book::factory() { story: &other, on_sale: true }).await?;

    app.get(page_of(&book)).await.assert_not_found();
    app.get(format!("/stories/another-story/books/{}", book.id))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn the_page_of_a_story_lists_its_books_that_can_be_bought(app: Application) -> laravel::Result<()> {
    let (_, story, chapters) = story().await?;
    let whole = create!(Book::factory() {
        story: &story,
        title: "The Lighthouse",
        price: 900_u32,
        on_sale: true,
    })
    .await?;
    create!(Book::factory() {
        story: &story,
        title: "The Lighthouse, part one",
        last_chapter_id: Some(chapters[0].id),
        on_sale: true,
    })
    .await?;
    create!(Book::factory() { story: &story, title: "Not on sale" }).await?;
    create!(Book::factory() {
        story: &story,
        title: "Nothing out",
        first_chapter_id: Some(chapters[3].id),
        on_sale: true,
    })
    .await?;
    create!(Book::factory() { on_sale: true }).await?;

    app.get("/stories/the-lighthouse")
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("books", 2)
        .equals("books.0.id", whole.id)
        .equals("books.0.title", "The Lighthouse")
        .equals("books.0.price", 900)
        .equals("books.0.currency", "eur")
        .equals("books.0.cover_url", json!(null))
        .equals("books.0.story.slug", "the-lighthouse")
        .equals("books.0.chapters", 3)
        .equals("books.1.title", "The Lighthouse, part one")
        .equals("books.1.chapters", 1);

    Ok(())
}

#[laravel::test]
async fn books_are_not_listed_while_the_site_takes_no_payments(app: Application) -> laravel::Result<()> {
    let (user, story, _) = story().await?;
    let writer = user.writer().first_or_fail().await?;
    create!(Book::factory() { story: &story, on_sale: true }).await?;

    app.get("/stories/the-lighthouse")
        .await
        .assert_inertia()
        .has_count("books", 0);
    app.get(format!("/writers/{}", writer.slug.unwrap_or_default()))
        .await
        .assert_inertia()
        .has_count("books", 0);

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn the_page_of_a_writer_lists_the_books_of_all_their_stories(app: Application) -> laravel::Result<()> {
    let (user, story, _) = story().await?;
    let writer = user.writer().first_or_fail().await?;
    let second = create!(Story::factory() { writer: &writer, title: "The Harbour" }).await?;
    create!(Chapter::factory() { story: &second, published_at: Some(laravel::now().timestamp()) }).await?;
    create!(Book::factory() { story: &story, title: "The Lighthouse", on_sale: true }).await?;
    create!(Book::factory() { story: &second, title: "The Harbour", on_sale: true }).await?;
    create!(Book::factory() { story: &second, title: "Not on sale" }).await?;
    let theirs = create!(Story::factory() { title: "Of someone else" }).await?;
    create!(Chapter::factory() { story: &theirs, published_at: Some(laravel::now().timestamp()) }).await?;
    create!(Book::factory() { story: &theirs, on_sale: true }).await?;

    app.get(format!("/writers/{}", writer.slug.unwrap_or_default()))
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("books", 2)
        .equals("books.0.title", "The Lighthouse")
        .equals("books.0.story.title", "The Lighthouse")
        .equals("books.1.title", "The Harbour")
        .equals("books.1.story.title", "The Harbour")
        .equals("books.1.story.slug", "the-harbour");

    Ok(())
}
