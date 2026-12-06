use app::models::{Book, Chapter, Purchase, ReleaseMode, Role, Story, Tier, User, Writer};
use laravel::model::create;
use laravel::testing::prelude::*;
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
