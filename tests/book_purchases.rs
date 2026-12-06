use app::models::{Book, Chapter, Purchase, ReleaseMode, Role, Story, Tier, User, Writer};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;
use spatie_permission::HasRoles;

/// The Lighthouse of Ada Quill, with four chapters that came out yesterday and stay closed for a month.
/// The third is kept for the tier Patron. The book Part two, for 7.00, has the second and the third chapter.
async fn book() -> laravel::Result<(User, Book, Vec<Chapter>)> {
    let user = User::factory().create().await?;
    user.assign_role(Role::Writer).await?;

    let writer = create!(Writer::factory() { user: &user, pen_name: "Ada Quill" }).await?;
    let patron = create!(Tier::factory() { writer: &writer, name: "Patron", level: 1 }).await?;
    let story = create!(Story::factory() {
        writer: &writer,
        title: "The Lighthouse",
        release_mode: ReleaseMode::ByDays,
        public_wait: 30u32,
    })
    .await?;
    let mut chapters = Vec::new();

    for position in 1..=4 {
        chapters.push(
            create!(Chapter::factory() {
                story: &story,
                position: position,
                title: format!("Chapter {position}"),
                published_at: Some(laravel::now().minus(1.day()).timestamp()),
                minimum_tier_id: (position == 3).then_some(patron.id),
            })
            .await?,
        );
    }

    let book = create!(Book::factory() {
        story: &story,
        title: "The Lighthouse, part two",
        price: 700_u32,
        first_chapter_id: Some(chapters[1].id),
        last_chapter_id: Some(chapters[2].id),
        on_sale: true,
    })
    .await?;

    Ok((user, book, chapters))
}

/// A reader who has the book.
async fn owner_of(book: &Book) -> laravel::Result<(User, Purchase)> {
    let reader = User::factory().create().await?;
    let purchase = create!(Purchase::factory() {
        user: &reader,
        story_id: book.story_id,
        book_id: Some(book.id),
    })
    .await?;

    Ok((reader, purchase))
}

/// The page a reader gets when they open a chapter: the chapter itself, or the one that says it is closed.
async fn opens(app: &Application, reader: &User, chapter: &Chapter, component: &str) {
    app.get(format!("/stories/the-lighthouse/chapters/{}", chapter.id))
        .acting_as(reader)
        .await
        .assert_inertia()
        .component(component);
}

#[laravel::test]
async fn a_book_opens_the_chapters_in_it_to_its_owner(app: Application) -> laravel::Result<()> {
    let (_, book, chapters) = book().await?;
    let (reader, _) = owner_of(&book).await?;
    let other = User::factory().create().await?;

    opens(&app, &reader, &chapters[0], "stories/chapters/Locked").await;
    opens(&app, &reader, &chapters[1], "stories/chapters/Show").await;
    // The file has this chapter too, so the tier it is kept for does not hold it back.
    opens(&app, &reader, &chapters[2], "stories/chapters/Show").await;
    opens(&app, &reader, &chapters[3], "stories/chapters/Locked").await;

    opens(&app, &other, &chapters[1], "stories/chapters/Locked").await;

    // The whole story is not theirs with it.
    app.get("/stories/the-lighthouse")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("bought", false);

    Ok(())
}

#[laravel::test]
async fn the_chapters_of_a_book_are_the_ones_it_has_now(app: Application) -> laravel::Result<()> {
    let (_, mut book, chapters) = book().await?;
    let (reader, _) = owner_of(&book).await?;

    laravel::model::update!(book {
        last_chapter_id: None::<u64>
    })
    .await?;

    opens(&app, &reader, &chapters[3], "stories/chapters/Show").await;

    Ok(())
}

#[laravel::test]
async fn a_book_whose_money_went_back_opens_nothing(app: Application) -> laravel::Result<()> {
    let (_, book, chapters) = book().await?;
    let (reader, mut purchase) = owner_of(&book).await?;

    purchase.take_back().await?;

    opens(&app, &reader, &chapters[1], "stories/chapters/Locked").await;
    opens(&app, &reader, &chapters[2], "stories/chapters/Locked").await;

    Ok(())
}

#[laravel::test]
async fn a_writer_cannot_delete_a_book_that_readers_bought(app: Application) -> laravel::Result<()> {
    let (user, book, _) = book().await?;
    let other = create!(Book::factory() { story_id: book.story_id }).await?;
    let (_, mut purchase) = owner_of(&book).await?;
    let books = format!("/writing/stories/{}/books", book.story_id);

    // The payment for it is kept, also when the money went back.
    purchase.take_back().await?;

    app.get(format!("{books}/{}/edit", book.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("bought", true);
    app.get(format!("{books}/{}/edit", other.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("bought", false);

    app.delete(format!("{books}/{}", book.id))
        .acting_as(&user)
        .await
        .assert_invalid(&["book"]);
    app.delete(format!("/writing/stories/{}", book.story_id))
        .acting_as(&user)
        .await
        .assert_invalid(&["story"]);
    app.delete(format!("{books}/{}", other.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    app.assert_database_has("books", json!({ "id": book.id })).await;
    app.assert_database_missing("books", json!({ "id": other.id })).await;

    Ok(())
}

#[laravel::test]
async fn whoever_has_a_book_downloads_it_as_often_as_they_like(app: Application) -> laravel::Result<()> {
    let (_, book, _) = book().await?;
    let (reader, _) = owner_of(&book).await?;
    let file = format!("/stories/the-lighthouse/books/{}/file", book.id);

    for _ in 0..2 {
        let response = app.get(&file).acting_as(&reader).await;

        response
            .assert_ok()
            .assert_download("the-lighthouse-part-two.epub")
            .assert_header("content-type", "application/epub+zip");
        assert!(response.text().contains("mimetypeapplication/epub+zip"));
    }

    Ok(())
}

#[laravel::test]
async fn the_file_of_a_book_is_only_for_whoever_has_it(app: Application) -> laravel::Result<()> {
    let (user, book, _) = book().await?;
    let (returned, mut purchase) = owner_of(&book).await?;
    let other = User::factory().create().await?;
    let admin = User::factory().create().await?;
    admin.assign_role(Role::Admin).await?;
    let (of_another_book, _) = owner_of(&create!(Book::factory() { story_id: book.story_id }).await?).await?;
    let file = format!("/stories/the-lighthouse/books/{}/file", book.id);

    purchase.take_back().await?;

    app.get(&file).await.assert_redirect_to("/login");

    for reader in [&returned, &other, &of_another_book] {
        app.get(&file).acting_as(reader).await.assert_forbidden();
    }
    for reader in [&user, &admin] {
        app.get(&file).acting_as(reader).await.assert_ok();
    }

    // A book is only found with its own story.
    let elsewhere = Story::factory().create().await?;

    app.get(format!(
        "/stories/{}/books/{}/file",
        elsewhere.slug.unwrap_or_default(),
        book.id
    ))
    .acting_as(&user)
    .await
    .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_page_of_a_book_offers_the_file_to_whoever_has_it(app: Application) -> laravel::Result<()> {
    let (user, mut book, _) = book().await?;
    let (reader, _) = owner_of(&book).await?;
    let other = User::factory().create().await?;
    let page = format!("/stories/the-lighthouse/books/{}", book.id);

    // The site takes no payments here, so the book is not for sale.
    app.get(&page)
        .acting_as(&reader)
        .await
        .assert_inertia()
        .component("stories/books/Show")
        .equals("for_sale", false)
        .equals("owned", true)
        .equals("download", true);
    app.get(&page)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("owned", false)
        .equals("download", true);
    app.get(&page).acting_as(&other).await.assert_not_found();
    app.get(&page).await.assert_not_found();

    // A reader keeps a book that its writer no longer sells.
    laravel::model::update!(book { on_sale: false }).await?;

    app.get(&page)
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("owned", true);

    Ok(())
}
