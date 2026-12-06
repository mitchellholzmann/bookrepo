use app::models::{Book, Chapter, Role, Story, User, Writer};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::json;
use spatie_permission::HasRoles;

/// A writer and their story The Lighthouse.
async fn story() -> laravel::Result<(User, Story)> {
    let user = User::factory().create().await?;
    user.assign_role(Role::Writer).await?;

    let writer = create!(Writer::factory() { user: &user }).await?;
    let story = create!(Story::factory() { writer: &writer, title: "The Lighthouse" }).await?;

    Ok((user, story))
}

/// Chapters of a story that are out, in reading order.
async fn chapters(story: &Story, titles: &[&str]) -> laravel::Result<Vec<Chapter>> {
    let mut chapters = Vec::new();

    for (position, title) in (1..).zip(titles) {
        chapters.push(
            create!(Chapter::factory() {
                story: story,
                position: position,
                title: *title,
                published_at: Some(laravel::now().timestamp()),
            })
            .await?,
        );
    }

    Ok(chapters)
}

#[laravel::test]
async fn a_writer_sees_the_books_of_a_story(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let chapters = chapters(&story, &["Arrival", "The lamp", "The storm"]).await?;
    create!(Chapter::factory() { story: &story, position: 4, title: "Morning" }).await?;
    create!(Book::factory() { story: &story, title: "The Lighthouse", price: 900_u32, on_sale: true }).await?;
    create!(Book::factory() {
        story: &story,
        title: "The Lighthouse, part one",
        first_chapter_id: Some(chapters[0].id),
        last_chapter_id: Some(chapters[1].id),
    })
    .await?;
    Book::factory().create().await?;

    app.get(format!("/writing/stories/{}/books", story.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/books/Index")
        .equals("story.title", "The Lighthouse")
        .equals("currency", "usd")
        .has_count("books", 2)
        .equals("books.0.title", "The Lighthouse")
        .equals("books.0.price", 900)
        .equals("books.0.on_sale", true)
        .equals("books.0.cover_url", json!(null))
        .equals("books.0.first_chapter", json!(null))
        .equals("books.0.last_chapter", json!(null))
        .equals("books.0.chapters", 4)
        .equals("books.0.chapters_out", 3)
        .equals("books.1.title", "The Lighthouse, part one")
        .equals("books.1.on_sale", false)
        .equals("books.1.first_chapter", "Arrival")
        .equals("books.1.last_chapter", "The lamp")
        .equals("books.1.chapters", 2)
        .equals("books.1.chapters_out", 2);

    Ok(())
}

#[laravel::test]
async fn a_book_follows_the_reading_order_of_its_story(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let chapters = chapters(&story, &["Arrival", "The lamp", "The storm", "Morning"]).await?;
    create!(Book::factory() {
        story: &story,
        first_chapter_id: Some(chapters[1].id),
        last_chapter_id: Some(chapters[2].id),
    })
    .await?;
    let books = format!("/writing/stories/{}/books", story.id);

    app.get(&books)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("books.0.chapters", 2);

    // Morning moves between the two chapters the book begins and ends with.
    story
        .arrange_chapters(&[chapters[0].id, chapters[1].id, chapters[3].id, chapters[2].id])
        .await?;

    app.get(&books)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("books.0.chapters", 3);

    Ok(())
}

#[laravel::test]
async fn a_writer_adds_a_book_of_the_whole_story(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let chapters = chapters(&story, &["Arrival"]).await?;
    create!(Chapter::factory() { story: &story, position: 2, title: "The lamp" }).await?;
    Chapter::factory().create().await?;
    let books = format!("/writing/stories/{}/books", story.id);

    app.get(format!("{books}/create"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/books/Create")
        .equals("story.title", "The Lighthouse")
        .equals("currency", "usd")
        .has_count("chapters", 2)
        .equals("chapters.0.id", chapters[0].id)
        .equals("chapters.0.title", "Arrival")
        .equals("chapters.0.state", "published")
        .equals("chapters.1.title", "The lamp")
        .equals("chapters.1.state", "draft");

    let response = app
        .post(&books)
        .acting_as(&user)
        .form([("title", "The Lighthouse"), ("price", "7,50"), ("language", "en")])
        .await;
    let book = Book::query().first_or_fail().await?;

    response
        .assert_redirect_to(format!("{books}/{}/edit", book.id))
        .assert_session_has("status", "The book is added. Give it a cover here.");

    app.assert_database_has(
        "books",
        json!({
            "story_id": story.id,
            "title": "The Lighthouse",
            "price": 750,
            "first_chapter_id": null,
            "last_chapter_id": null,
            "on_sale": false,
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_writer_adds_a_book_of_a_part_of_the_story(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let chapters = chapters(&story, &["Arrival", "The lamp", "The storm"]).await?;

    app.post(format!("/writing/stories/{}/books", story.id))
        .acting_as(&user)
        .form([
            ("title", "The Lighthouse, part two".to_string()),
            ("price", "4".to_string()),
            ("language", "nl".to_string()),
            ("first_chapter", chapters[1].id.to_string()),
            ("last_chapter", chapters[2].id.to_string()),
            ("on_sale", "true".to_string()),
        ])
        .await
        .assert_redirect();

    app.assert_database_has(
        "books",
        json!({
            "title": "The Lighthouse, part two",
            "price": 400,
            "first_chapter_id": chapters[1].id,
            "last_chapter_id": chapters[2].id,
            "on_sale": true,
            "language": "nl",
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_book_can_be_a_single_chapter(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let chapters = chapters(&story, &["Arrival", "The lamp"]).await?;

    app.post(format!("/writing/stories/{}/books", story.id))
        .acting_as(&user)
        .form([
            ("title", "The lamp".to_string()),
            ("price", "2".to_string()),
            ("language", "en".to_string()),
            ("first_chapter", chapters[1].id.to_string()),
            ("last_chapter", chapters[1].id.to_string()),
        ])
        .await
        .assert_redirect();

    let book = Book::query().first_or_fail().await?;

    assert_eq!(book.chapters().await?.count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_book_begins_and_ends_with_chapters_of_its_story_in_reading_order(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let chapters = chapters(&story, &["Arrival", "The lamp"]).await?;
    let other = Chapter::factory().create().await?;
    let books = format!("/writing/stories/{}/books", story.id);

    for (first, last, refused) in [
        (other.id, chapters[1].id, "first_chapter"),
        (chapters[0].id, other.id, "last_chapter"),
        (chapters[1].id, chapters[0].id, "last_chapter"),
    ] {
        app.post(&books)
            .acting_as(&user)
            .form([
                ("title", "The Lighthouse".to_string()),
                ("price", "5".to_string()),
                ("language", "en".to_string()),
                ("first_chapter", first.to_string()),
                ("last_chapter", last.to_string()),
            ])
            .await
            .assert_invalid(&[refused]);
    }

    app.assert_database_empty("books").await;

    Ok(())
}

#[laravel::test]
async fn a_book_needs_a_title_and_a_price_the_site_takes(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let books = format!("/writing/stories/{}/books", story.id);

    for price in ["", "free", "0.99", "10000", "-5"] {
        app.post(&books)
            .acting_as(&user)
            .form([("title", "The Lighthouse"), ("price", price), ("language", "en")])
            .await
            .assert_invalid(&["price"]);
    }

    app.post(&books)
        .acting_as(&user)
        .form([("title", ""), ("price", "5"), ("language", "en")])
        .await
        .assert_invalid(&["title"]);

    app.assert_database_empty("books").await;

    Ok(())
}

#[laravel::test]
async fn a_book_is_written_in_a_language_that_e_readers_know(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let books = format!("/writing/stories/{}/books", story.id);

    for language in ["", "Dutch", "n", "nl_NL", "nl-", "e n"] {
        app.post(&books)
            .acting_as(&user)
            .form([("title", "De vuurtoren"), ("price", "5"), ("language", language)])
            .await
            .assert_invalid(&["language"]);
    }

    app.assert_database_empty("books").await;

    for language in ["nl", "fil", "pt-BR", "zh-Hant-TW"] {
        app.post(&books)
            .acting_as(&user)
            .form([("title", "De vuurtoren"), ("price", "5"), ("language", language)])
            .await
            .assert_redirect();

        app.assert_database_has("books", json!({ "language": language })).await;
    }

    Ok(())
}

#[laravel::test]
async fn a_writer_changes_a_book(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let chapters = chapters(&story, &["Arrival", "The lamp"]).await?;
    let book = create!(Book::factory() {
        story: &story,
        title: "The Lighthouse",
        first_chapter_id: Some(chapters[0].id),
        on_sale: true,
    })
    .await?;
    let books = format!("/writing/stories/{}/books", story.id);

    app.get(format!("{books}/{}/edit", book.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("writing/books/Edit")
        .equals("story.title", "The Lighthouse")
        .equals("book.title", "The Lighthouse")
        .equals("book.price", 500)
        .equals("book.first_chapter_id", chapters[0].id)
        .equals("book.last_chapter_id", json!(null))
        .equals("book.on_sale", true)
        .equals("book.language", "en")
        .equals("book.cover_url", json!(null))
        .equals("currency", "usd")
        .has_count("chapters", 2);

    app.put(format!("{books}/{}", book.id))
        .acting_as(&user)
        .form([
            ("title", "The Lighthouse, part one".to_string()),
            ("price", "6.25".to_string()),
            ("language", "en".to_string()),
            ("first_chapter", String::new()),
            ("last_chapter", chapters[0].id.to_string()),
        ])
        .await
        .assert_redirect_to(&books)
        .assert_session_has("status", "The book is saved.");

    app.assert_database_has(
        "books",
        json!({
            "id": book.id,
            "title": "The Lighthouse, part one",
            "price": 625,
            "first_chapter_id": null,
            "last_chapter_id": chapters[0].id,
            "on_sale": false,
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_writer_deletes_a_book(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let book = create!(Book::factory() { story: &story }).await?;
    let kept = create!(Book::factory() { story: &story }).await?;

    app.delete(format!("/writing/stories/{}/books/{}", story.id, book.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/writing/stories/{}/books", story.id))
        .assert_session_has("status", "The book is deleted.");

    app.assert_model_missing(&book).await;
    app.assert_model_exists(&kept).await;

    Ok(())
}

#[laravel::test]
async fn a_chapter_that_a_book_begins_or_ends_with_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let chapters = chapters(&story, &["Arrival", "The lamp", "The storm"]).await?;
    create!(Book::factory() {
        story: &story,
        first_chapter_id: Some(chapters[0].id),
        last_chapter_id: Some(chapters[2].id),
    })
    .await?;
    let address = |chapter: &Chapter| format!("/writing/stories/{}/chapters/{}", story.id, chapter.id);

    for chapter in [&chapters[0], &chapters[2]] {
        app.get(format!("{}/edit", address(chapter)))
            .acting_as(&user)
            .await
            .assert_inertia()
            .equals("marks_a_book", true);
        app.delete(address(chapter))
            .acting_as(&user)
            .await
            .assert_invalid(&["chapter"]);

        app.assert_model_exists(chapter).await;
    }

    app.get(format!("{}/edit", address(&chapters[1])))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("marks_a_book", false);
    app.delete(address(&chapters[1]))
        .acting_as(&user)
        .await
        .assert_session_has("status", "The chapter is deleted.");

    app.assert_model_missing(&chapters[1]).await;

    Ok(())
}

#[laravel::test]
async fn deleting_a_story_removes_its_books(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let chapters = chapters(&story, &["Arrival", "The lamp"]).await?;
    create!(Book::factory() {
        story: &story,
        first_chapter_id: Some(chapters[0].id),
        last_chapter_id: Some(chapters[1].id),
    })
    .await?;

    app.delete(format!("/writing/stories/{}", story.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/writing/stories");

    app.assert_database_empty("books").await;
    app.assert_database_empty("chapters").await;

    Ok(())
}

#[laravel::test]
async fn a_book_is_only_found_under_its_own_story(app: Application) -> laravel::Result<()> {
    let (user, story) = story().await?;
    let writer = user.writer().first_or_fail().await?;
    let other = create!(Story::factory() { writer: &writer }).await?;
    let book = create!(Book::factory() { story: &other }).await?;
    let address = format!("/writing/stories/{}/books/{}", story.id, book.id);

    app.get(format!("{address}/edit"))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.put(&address)
        .acting_as(&user)
        .form([("title", "Mine now"), ("price", "5"), ("language", "en")])
        .await
        .assert_not_found();
    app.delete(&address).acting_as(&user).await.assert_not_found();

    app.assert_model_exists(&book).await;

    Ok(())
}

#[laravel::test]
async fn a_writer_cannot_touch_the_books_of_another_writer(app: Application) -> laravel::Result<()> {
    let (user, _) = story().await?;
    let book = create!(Book::factory() { title: "Theirs" }).await?;
    let books = format!("/writing/stories/{}/books", book.story_id);

    app.get(&books).acting_as(&user).await.assert_forbidden();
    app.get(format!("{books}/create"))
        .acting_as(&user)
        .await
        .assert_forbidden();
    app.post(&books)
        .acting_as(&user)
        .form([("title", "Mine"), ("price", "5"), ("language", "en")])
        .await
        .assert_forbidden();
    app.get(format!("{books}/{}/edit", book.id))
        .acting_as(&user)
        .await
        .assert_forbidden();
    app.put(format!("{books}/{}", book.id))
        .acting_as(&user)
        .form([("title", "Mine"), ("price", "5"), ("language", "en")])
        .await
        .assert_forbidden();
    app.delete(format!("{books}/{}", book.id))
        .acting_as(&user)
        .await
        .assert_forbidden();

    app.assert_database_count("books", 1).await;
    app.assert_database_has("books", json!({ "id": book.id, "title": "Theirs" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn readers_cannot_make_books(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let story = Story::factory().create().await?;
    let books = format!("/writing/stories/{}/books", story.id);

    app.get(&books).acting_as(&reader).await.assert_forbidden();
    app.post(&books)
        .acting_as(&reader)
        .form([("title", "Mine"), ("price", "5"), ("language", "en")])
        .await
        .assert_forbidden();
    app.get(&books).await.assert_redirect_to("/login");

    app.assert_database_empty("books").await;

    Ok(())
}

#[laravel::test]
async fn a_writer_gives_a_book_a_cover_of_its_own(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let (user, story) = story().await?;
    let book = create!(Book::factory() { story: &story }).await?;
    let books = format!("/writing/stories/{}/books", story.id);

    app.post(format!("{books}/{}/cover", book.id))
        .acting_as(&user)
        .attach("cover", Attachment::fake_image("front.png", 1000, 1000))
        .await
        .assert_redirect_to(format!("{books}/{}/edit", book.id))
        .assert_session_has("status", "The cover is saved.");

    let url = book.cover_url().await?.expect("the book has a cover");

    assert!(url.contains("/storage/"), "{url} is not on the public disk");
    assert!(url.ends_with(".jpg"), "{url} is not the upright version");
    assert_eq!(story.cover_url().await?, None);

    app.get(format!("{books}/{}/edit", book.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("book.cover_url", url.as_str());
    app.get(&books)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("books.0.cover_url", url.as_str());

    app.delete(format!("{books}/{}/cover", book.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("{books}/{}/edit", book.id))
        .assert_session_has("status", "The cover is removed.");

    app.assert_database_empty("media").await;
    assert_eq!(book.cover_url().await?, None);

    Ok(())
}

#[laravel::test]
async fn the_cover_of_a_book_must_be_a_jpeg_or_png_image(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let (user, story) = story().await?;
    let book = create!(Book::factory() { story: &story }).await?;

    app.post(format!("/writing/stories/{}/books/{}/cover", story.id, book.id))
        .acting_as(&user)
        .attach("cover", Attachment::from_data("not an image", "front.png"))
        .await
        .assert_invalid(&["cover"]);

    app.assert_database_empty("media").await;

    Ok(())
}

#[laravel::test]
async fn only_the_writer_of_a_story_changes_the_covers_of_its_books(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let (user, story) = story().await?;
    let book = Book::factory().create().await?;
    let theirs = format!("/writing/stories/{}/books/{}/cover", book.story_id, book.id);
    let misplaced = format!("/writing/stories/{}/books/{}/cover", story.id, book.id);

    app.post(&theirs)
        .acting_as(&user)
        .attach("cover", Attachment::fake_image("front.png", 600, 900))
        .await
        .assert_forbidden();
    app.delete(&theirs).acting_as(&user).await.assert_forbidden();
    app.post(&misplaced)
        .acting_as(&user)
        .attach("cover", Attachment::fake_image("front.png", 600, 900))
        .await
        .assert_not_found();

    app.assert_database_empty("media").await;

    Ok(())
}

#[laravel::test]
async fn the_cover_of_a_book_goes_away_with_the_book_or_its_story(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let (user, story) = story().await?;
    let books = format!("/writing/stories/{}/books", story.id);

    for _ in 0..2 {
        let book = create!(Book::factory() { story: &story }).await?;

        app.post(format!("{books}/{}/cover", book.id))
            .acting_as(&user)
            .attach("cover", Attachment::fake_image("front.png", 600, 900))
            .await
            .assert_redirect();
    }

    app.assert_database_count("media", 2).await;

    let book = Book::query().first_or_fail().await?;

    app.delete(format!("{books}/{}", book.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    app.assert_database_count("media", 1).await;

    app.delete(format!("/writing/stories/{}", story.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    app.assert_database_empty("media").await;

    Ok(())
}
