use std::collections::BTreeMap;

use app::jobs::RecordPaidCheckout;
use app::mail::PaymentReceipt;
use app::models::{Book, Chapter, Payment, Purchase, ReleaseMode, Role, Story, Tier, User, Writer};
use laravel::http::Method;
use laravel::http::client::{self, HttpFake};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;
use spatie_laravel_stripe_webhooks::webhook_client::WebhookCall;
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

fn page_of(book: &Book) -> String {
    format!("/stories/the-lighthouse/books/{}", book.id)
}

/// The checkout `cs_test_book` of a reader for a book, as Stripe has it.
fn checkout(reader: &User, book: &Book, status: &str, payment_status: &str) -> Value {
    json!({
        "id": "cs_test_book",
        "mode": "payment",
        "status": status,
        "payment_status": payment_status,
        "payment_intent": if status == "complete" { json!("pi_test_book") } else { json!(null) },
        "amount_total": 700,
        "currency": "eur",
        "client_secret": "cs_secret_example",
        "customer": null,
        "customer_details": { "email": reader.email },
        "subscription": null,
        "setup_intent": null,
        "metadata": {
            "purpose": "purchase",
            "user_id": reader.id.to_string(),
            "story_id": book.story_id.to_string(),
            "book_id": book.id.to_string(),
        },
    })
}

/// Stripe, knowing the checkout `cs_test_book` as given.
fn stripe(checkout: Value) -> HttpFake {
    client::fake()
        .with("api.stripe.com/v1/checkout/sessions/cs_test_book*", checkout)
        .prevent_stray_requests()
}

/// Stripe reports that a checkout is finished.
async fn report(app: &Application, checkout: Value) {
    let moment = laravel::now().timestamp().to_string();

    app.job(RecordPaidCheckout {
        webhook_call: WebhookCall {
            id: 1,
            name: "stripe".into(),
            url: "http://localhost/api/stripe/webhook".into(),
            headers: BTreeMap::new(),
            payload: json!({ "id": "evt_test", "type": "checkout.session.completed", "data": { "object": checkout } }),
            attachments: None,
            exception: None,
            created_at: moment.clone(),
            updated_at: moment,
        },
    })
    .await
    .assert_succeeded();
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

#[laravel::test(app = taking_payments)]
async fn a_reader_pays_for_a_book_in_a_form_of_stripe_inside_the_site(app: Application) -> laravel::Result<()> {
    let (_, book, _) = book().await?;
    let reader = User::factory().create().await?;
    let (reader_id, story_id, book_id) = (reader.id.to_string(), book.story_id.to_string(), book.id.to_string());

    app.get(page_of(&book))
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("for_sale", true)
        .equals("owned", false)
        .equals("download", false);

    let http = client::fake()
        .with(
            "api.stripe.com/v1/checkout/sessions",
            json!({
                "id": "cs_test_book",
                "mode": "payment",
                "status": "open",
                "client_secret": "cs_secret_example",
                "customer": null,
                "subscription": null,
                "setup_intent": null,
            }),
        )
        .prevent_stray_requests();

    app.get(format!("{}/purchase/create", page_of(&book)))
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .component("stories/books/purchase/Create")
        .equals("story.slug", "the-lighthouse")
        .equals("book.id", book.id)
        .equals("book.title", "The Lighthouse, part two")
        .equals("price", 700)
        .equals("currency", "eur")
        .equals("stripe_key", "pk_test_example")
        .equals("client_secret", "cs_secret_example");

    http.assert_sent(|request| {
        let data = request.data();

        request.method() == Method::POST
            && request.url().ends_with("/v1/checkout/sessions")
            && data["mode"] == "payment"
            && data["ui_mode"] == "embedded_page"
            && data["line_items[0][price_data][currency]"] == "eur"
            && data["line_items[0][price_data][unit_amount]"] == "700"
            && data["line_items[0][price_data][product_data][name]"] == "The Lighthouse, part two (EPUB book)"
            && data["metadata[purpose]"] == "purchase"
            && data["metadata[user_id]"] == reader_id
            && data["metadata[story_id]"] == story_id
            && data["metadata[book_id]"] == book_id
            && data.get("metadata[chapter_id]").is_none()
            && data["customer_email"] == reader.email
            && data["return_url"].as_str().is_some_and(|url| {
                url.ends_with(&format!(
                    "/stories/the-lighthouse/books/{book_id}/purchase?session_id={{CHECKOUT_SESSION_ID}}"
                ))
            })
    });

    // Nothing is kept until the money is paid.
    app.assert_database_empty("purchases").await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_book_that_is_not_for_sale_has_no_page_to_pay(app: Application) -> laravel::Result<()> {
    let (_, mut book, _) = book().await?;
    let reader = User::factory().create().await?;
    let not_out = create!(Chapter::factory() { story_id: book.story_id, position: 5 }).await?;
    let without_chapters = create!(Book::factory() {
        story_id: book.story_id,
        first_chapter_id: Some(not_out.id),
        on_sale: true,
    })
    .await?;
    let of_another_story = create!(Book::factory() { on_sale: true }).await?;
    let http = client::fake().prevent_stray_requests();

    app.get(format!("{}/purchase/create", page_of(&book)))
        .await
        .assert_redirect_to("/login");

    for other in [&without_chapters, &of_another_story] {
        app.get(format!("{}/purchase/create", page_of(other)))
            .acting_as(&reader)
            .await
            .assert_not_found();
    }

    laravel::model::update!(book { on_sale: false }).await?;

    app.get(format!("{}/purchase/create", page_of(&book)))
        .acting_as(&reader)
        .await
        .assert_not_found();

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn no_book_is_sold_while_the_site_takes_no_payments(app: Application) -> laravel::Result<()> {
    let (_, book, _) = book().await?;
    let reader = User::factory().create().await?;

    app.get(format!("{}/purchase/create", page_of(&book)))
        .acting_as(&reader)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn whoever_has_a_book_is_not_asked_to_pay_for_it(app: Application) -> laravel::Result<()> {
    let (user, book, _) = book().await?;
    let (reader, _) = owner_of(&book).await?;
    let http = client::fake().prevent_stray_requests();

    for someone in [&reader, &user] {
        app.get(format!("{}/purchase/create", page_of(&book)))
            .acting_as(someone)
            .await
            .assert_redirect_to(page_of(&book))
            .assert_session_has("status", "You can already download The Lighthouse, part two.");
    }

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_paid_book_is_kept_once_and_is_there_when_the_reader_comes_back(app: Application) -> laravel::Result<()> {
    let (_, book, chapters) = book().await?;
    let reader = User::factory().create().await?;
    let _http = stripe(checkout(&reader, &book, "complete", "paid"));

    for _ in 0..2 {
        app.get(format!("{}/purchase?session_id=cs_test_book", page_of(&book)))
            .acting_as(&reader)
            .await
            .assert_redirect_to(page_of(&book))
            .assert_session_has(
                "status",
                "Thank you! The Lighthouse, part two is yours. Download it here whenever you like.",
            );
    }

    let purchase = Purchase::query().first_or_fail().await?;

    assert_eq!(purchase.user_id, reader.id);
    assert_eq!(purchase.story_id, book.story_id);
    assert_eq!(purchase.book_id, Some(book.id));
    assert_eq!(purchase.chapter_id, None);
    assert_eq!(purchase.stripe_checkout_session_id, "cs_test_book");

    let payment = Payment::query().first_or_fail().await?;
    let story = Story::find_or_fail(book.story_id).await?;

    assert_eq!(payment.purchase_id, Some(purchase.id));
    assert_eq!(payment.user_id, Some(reader.id));
    assert_eq!(payment.writer_id, story.writer_id);
    assert_eq!(payment.amount, 700);
    assert_eq!(payment.currency, "eur");
    assert_eq!(payment.stripe_payment_intent_id.as_deref(), Some("pi_test_book"));

    app.assert_database_count("purchases", 1).await;
    app.assert_database_count("payments", 1).await;

    app.get(page_of(&book))
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("owned", true)
        .equals("download", true);
    app.get(format!("{}/file", page_of(&book)))
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_download("the-lighthouse-part-two.epub");
    opens(&app, &reader, &chapters[1], "stories/chapters/Show").await;
    opens(&app, &reader, &chapters[0], "stories/chapters/Locked").await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_book_the_bank_has_not_paid_yet_is_not_theirs(app: Application) -> laravel::Result<()> {
    let (_, book, _) = book().await?;
    let reader = User::factory().create().await?;
    let _http = stripe(checkout(&reader, &book, "complete", "unpaid"));

    app.get(format!("{}/purchase?session_id=cs_test_book", page_of(&book)))
        .acting_as(&reader)
        .await
        .assert_redirect_to(page_of(&book))
        .assert_session_has(
            "status",
            "Thank you! Your payment is on its way. The Lighthouse, part two is yours when the bank has paid it, which can take a few days.",
        );

    app.assert_database_empty("purchases").await;
    app.assert_database_empty("payments").await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_checkout_for_a_book_that_is_not_finished_leads_back_to_the_page_to_pay(
    app: Application,
) -> laravel::Result<()> {
    let (_, book, _) = book().await?;
    let reader = User::factory().create().await?;
    let _http = stripe(checkout(&reader, &book, "open", "unpaid"));

    app.get(format!("{}/purchase?session_id=cs_test_book", page_of(&book)))
        .acting_as(&reader)
        .await
        .assert_redirect_to(format!("{}/purchase/create", page_of(&book)));

    app.assert_database_empty("purchases").await;

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn only_the_readers_own_checkout_for_this_book_counts(app: Application) -> laravel::Result<()> {
    let (_, book, chapters) = book().await?;
    let other = create!(Book::factory() { story_id: book.story_id, on_sale: true }).await?;
    let reader = User::factory().create().await?;
    let someone_else = User::factory().create().await?;
    let back = format!("{}/purchase?session_id=cs_test_book", page_of(&book));

    {
        let _http = stripe(checkout(&reader, &book, "complete", "paid"));

        app.get(&back).acting_as(&someone_else).await.assert_not_found();
        app.get(format!("{}/purchase?session_id=cs_test_book", page_of(&other)))
            .acting_as(&reader)
            .await
            .assert_not_found();
        // A checkout for a book buys neither the whole story nor a chapter of it.
        app.get("/stories/the-lighthouse/purchase?session_id=cs_test_book")
            .acting_as(&reader)
            .await
            .assert_not_found();
        app.get(format!(
            "/stories/the-lighthouse/chapters/{}/purchase?session_id=cs_test_book",
            chapters[1].id
        ))
        .acting_as(&reader)
        .await
        .assert_not_found();
    }

    // And a checkout for the whole story does not buy a book of it.
    let mut of_the_story = checkout(&reader, &book, "complete", "paid");
    of_the_story["metadata"]
        .as_object_mut()
        .expect("the details of the checkout")
        .remove("book_id");
    let _http = stripe(of_the_story);

    app.get(&back).acting_as(&reader).await.assert_not_found();

    app.assert_database_empty("purchases").await;

    Ok(())
}

#[laravel::test]
async fn a_book_that_stripe_reports_as_paid_is_kept_once(app: Application) -> laravel::Result<()> {
    let (_, book, _) = book().await?;
    let reader = User::factory().create().await?;

    report(&app, checkout(&reader, &book, "complete", "unpaid")).await;

    app.assert_database_empty("purchases").await;

    for _ in 0..2 {
        report(&app, checkout(&reader, &book, "complete", "paid")).await;
    }

    app.assert_database_count("purchases", 1).await;
    app.assert_database_count("payments", 1).await;
    app.assert_database_has(
        "purchases",
        json!({ "user_id": reader.id, "story_id": book.story_id, "book_id": book.id, "chapter_id": null }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_reported_book_that_is_gone_or_of_another_story_is_left_alone(app: Application) -> laravel::Result<()> {
    let (_, book, _) = book().await?;
    let reader = User::factory().create().await?;
    let of_another_story = Book::factory().create().await?;
    let mut misplaced = checkout(&reader, &book, "complete", "paid");
    misplaced["metadata"]["book_id"] = json!(of_another_story.id.to_string());
    let mut gone = checkout(&reader, &book, "complete", "paid");
    gone["metadata"]["book_id"] = json!("999999");
    let mut unreadable = checkout(&reader, &book, "complete", "paid");
    unreadable["metadata"]["book_id"] = json!("a book");

    for other in [misplaced, gone, unreadable] {
        report(&app, other).await;
    }

    // Not kept as the whole story either.
    app.assert_database_empty("purchases").await;
    app.assert_database_empty("payments").await;

    Ok(())
}

#[laravel::test]
async fn a_reader_finds_their_books_on_one_page(app: Application) -> laravel::Result<()> {
    let (_, book, _) = book().await?;
    let (reader, _) = owner_of(&book).await?;
    let another = create!(Book::factory() { title: "A book of tides" }).await?;
    let returned = create!(Book::factory() { title: "Given back" }).await?;
    let never_bought = Book::factory().create().await?;

    create!(Purchase::factory() { user: &reader, story_id: another.story_id, book_id: Some(another.id) }).await?;
    create!(Purchase::factory() {
        user: &reader,
        story_id: returned.story_id,
        book_id: Some(returned.id),
        refunded_at: Some(laravel::now().timestamp()),
    })
    .await?;
    // A chapter or a story that was bought is not a book.
    create!(Purchase::factory() { user: &reader, story_id: never_bought.story_id }).await?;

    app.get("/books")
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .component("books/Index")
        .has_count("books", 2)
        .equals("books.0.id", another.id)
        .equals("books.0.title", "A book of tides")
        .equals("books.1.id", book.id)
        .equals("books.1.title", "The Lighthouse, part two")
        .equals("books.1.story.title", "The Lighthouse")
        .equals("books.1.story.slug", "the-lighthouse")
        .equals("books.1.writer", "Ada Quill")
        .equals("books.1.cover_url", json!(null));

    let other = User::factory().create().await?;

    app.get("/books")
        .acting_as(&other)
        .await
        .assert_inertia()
        .has_count("books", 0);
    app.get("/books").await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn the_buyer_of_a_book_gets_a_receipt_by_email(app: Application) -> laravel::Result<()> {
    let (_, book, _) = book().await?;
    let reader = User::factory().create().await?;
    let mail = mail::fake();

    for _ in 0..2 {
        report(&app, checkout(&reader, &book, "complete", "paid")).await;
    }

    let page = format!("{}\"", page_of(&book));

    mail.assert_queued_times::<PaymentReceipt>(1);
    mail.assert_queued_where::<PaymentReceipt>(|queued| {
        queued.has_to(&reader.email)
            && queued.subject() == "Your receipt for EUR 7.00 to Ada Quill"
            && queued.html().is_some_and(|html| {
                html.contains("Your payment for the book The Lighthouse, part two came through.")
                    && html.contains("The Lighthouse, part two, book")
                    && html.contains(&page)
                    && html.contains("Download it on")
                    && !html.contains("Read it on")
            })
    });

    Ok(())
}

#[laravel::test]
async fn a_bought_book_stands_among_the_payments_of_its_reader_and_its_writer(app: Application) -> laravel::Result<()> {
    let (user, book, _) = book().await?;
    let reader = create!(User::factory() { name: "Ben" }).await?;

    report(&app, checkout(&reader, &book, "complete", "paid")).await;

    app.get("/payments")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .has_count("payments.data", 1)
        .equals("payments.data.0.amount", 700)
        .equals("payments.data.0.book", "The Lighthouse, part two")
        .equals("payments.data.0.story", "The Lighthouse")
        .equals("payments.data.0.chapter", json!(null));
    app.get("/writing/payments")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("payments.data", 1)
        .equals("payments.data.0.reader", "Ben")
        .equals("payments.data.0.book", "The Lighthouse, part two")
        .equals("payments.data.0.chapter", json!(null));

    Ok(())
}

#[laravel::test(app = taking_payments)]
async fn a_closed_chapter_points_to_the_books_it_is_in(app: Application) -> laravel::Result<()> {
    let (_, book, chapters) = book().await?;
    create!(Book::factory() { story_id: book.story_id, title: "Not for sale" }).await?;
    let chapter = |index: usize| format!("/stories/the-lighthouse/chapters/{}", chapters[index].id);

    // Also for the chapter that is kept for a tier and is sold in no other way.
    for index in [1, 2] {
        app.get(chapter(index))
            .await
            .assert_inertia()
            .component("stories/chapters/Locked")
            .has_count("offers.books", 1)
            .equals("offers.books.0.id", book.id)
            .equals("offers.books.0.title", "The Lighthouse, part two")
            .equals("offers.books.0.price", 700);
    }

    app.get(chapter(0)).await.assert_inertia().has_count("offers.books", 0);

    Ok(())
}

#[laravel::test]
async fn a_closed_chapter_points_to_no_book_while_the_site_takes_no_payments(app: Application) -> laravel::Result<()> {
    let (_, _, chapters) = book().await?;

    app.get(format!("/stories/the-lighthouse/chapters/{}", chapters[1].id))
        .await
        .assert_inertia()
        .component("stories/chapters/Locked")
        .has_count("offers.books", 0);

    Ok(())
}
