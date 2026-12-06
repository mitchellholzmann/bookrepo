use std::io::{Cursor, Read};

use app::models::{Book, Chapter, Role, Story, User, Writer};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use spatie_permission::HasRoles;
use zip::ZipArchive;

/// The writer Ada Keeper and her story The Lighthouse, with three chapters that are out and one that is not.
async fn story() -> laravel::Result<(User, Story, Vec<Chapter>)> {
    let user = User::factory().create().await?;
    user.assign_role(Role::Writer).await?;

    let writer = create!(Writer::factory() { user: &user, pen_name: "Ada Keeper" }).await?;
    let story = create!(Story::factory() { writer: &writer, title: "The Lighthouse" }).await?;
    let mut chapters = Vec::new();

    for (position, title) in (1..).zip(["Arrival", "The lamp", "The storm"]) {
        chapters.push(
            create!(Chapter::factory() {
                story: &story,
                position: position,
                title: title,
                body: format!("<p>The text of {title}.</p>"),
                published_at: Some(laravel::now().timestamp()),
            })
            .await?,
        );
    }

    chapters.push(create!(Chapter::factory() { story: &story, position: 4, title: "Morning" }).await?);

    Ok((user, story, chapters))
}

fn names(epub: Vec<u8>) -> Vec<String> {
    ZipArchive::new(Cursor::new(epub))
        .expect("a zip archive")
        .file_names()
        .map(|name| name.expect("a name").into_owned())
        .collect()
}

fn file(epub: &[u8], name: &str) -> String {
    let mut text = String::new();
    ZipArchive::new(Cursor::new(epub))
        .expect("a zip archive")
        .by_name(name)
        .unwrap_or_else(|_| panic!("{name} is not in the book"))
        .read_to_string(&mut text)
        .expect("text");

    text
}

#[laravel::test]
async fn the_file_of_a_book_has_the_chapters_in_it_that_are_out(_app: Application) -> laravel::Result<()> {
    let (_, story, chapters) = story().await?;
    let book = create!(Book::factory() {
        story: &story,
        title: "The Lighthouse, part two",
        first_chapter_id: Some(chapters[1].id),
        language: "nl",
    })
    .await?;

    let epub = book.epub().await?;
    let package = file(&epub, "OEBPS/package.opf");

    assert!(
        package.contains("<dc:title>The Lighthouse, part two</dc:title>"),
        "{package}"
    );
    assert!(package.contains("<dc:creator>Ada Keeper</dc:creator>"), "{package}");
    assert!(package.contains("<dc:language>nl</dc:language>"), "{package}");
    assert!(
        package.contains(&format!(
            "/stories/{}/books/{}</dc:identifier>",
            story.slug.as_deref().unwrap_or_default(),
            book.id
        )),
        "{package}"
    );

    let first = file(&epub, "OEBPS/chapter-001.xhtml");
    let second = file(&epub, "OEBPS/chapter-002.xhtml");

    assert!(
        first.contains("<h1>The lamp</h1>") && first.contains("<p>The text of The lamp.</p>"),
        "{first}"
    );
    assert!(second.contains("<h1>The storm</h1>"), "{second}");
    assert!(
        !names(epub).contains(&"OEBPS/chapter-003.xhtml".to_string()),
        "a chapter that is not out is in the book"
    );

    Ok(())
}

#[laravel::test]
async fn the_file_of_a_book_has_its_cover_or_else_the_one_of_its_story(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let (user, story, _) = story().await?;
    let book = create!(Book::factory() { story: &story }).await?;
    let other = create!(Book::factory() { story: &story }).await?;
    let cover = "OEBPS/cover.jpg".to_string();

    assert!(!names(book.epub().await?).contains(&cover));

    app.post(format!("/writing/stories/{}/books/{}/cover", story.id, book.id))
        .acting_as(&user)
        .attach("cover", Attachment::fake_image("front.png", 600, 900))
        .await
        .assert_redirect();

    assert!(names(book.epub().await?).contains(&cover));
    assert!(!names(other.epub().await?).contains(&cover));

    app.post(format!("/writing/stories/{}/cover", story.id))
        .acting_as(&user)
        .attach("cover", Attachment::fake_image("front.png", 600, 900))
        .await
        .assert_redirect();

    assert!(names(other.epub().await?).contains(&cover));

    Ok(())
}

#[laravel::test]
async fn a_writer_downloads_the_file_of_a_book(app: Application) -> laravel::Result<()> {
    let (user, story, _) = story().await?;
    let book = create!(Book::factory() { story: &story, title: "The Lighthouse: Part One!" }).await?;
    let address = format!("/writing/stories/{}/books/{}", story.id, book.id);

    app.get(format!("{address}/edit"))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("book.chapters_out", 3);

    let response = app.get(format!("{address}/file")).acting_as(&user).await;

    response
        .assert_ok()
        .assert_download("the-lighthouse-part-one.epub")
        .assert_header("content-type", "application/epub+zip");
    assert!(response.text().contains("mimetypeapplication/epub+zip"));

    Ok(())
}

#[laravel::test]
async fn only_the_writer_of_a_story_downloads_the_files_of_its_books(app: Application) -> laravel::Result<()> {
    let (user, story, _) = story().await?;
    let reader = User::factory().create().await?;
    let book = Book::factory().create().await?;
    let theirs = format!("/writing/stories/{}/books/{}/file", book.story_id, book.id);
    let misplaced = format!("/writing/stories/{}/books/{}/file", story.id, book.id);

    app.get(&theirs).acting_as(&user).await.assert_forbidden();
    app.get(&theirs).acting_as(&reader).await.assert_forbidden();
    app.get(&misplaced).acting_as(&user).await.assert_not_found();
    app.get(&theirs).await.assert_redirect_to("/login");

    Ok(())
}
