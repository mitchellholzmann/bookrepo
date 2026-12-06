use laravel::db;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

const SECRET: &str = "whsec_test";
/// An event this site does nothing with, so that only receiving it is tested.
const BODY: &str = r#"{"id":"evt_test","type":"charge.succeeded","data":{"object":{"id":"ch_test"}}}"#;
/// What Stripe would send along with the body above: the HMAC-SHA256 of `1700000000.` and the body, keyed with the secret.
const SIGNATURE: &str = "t=1700000000,v1=84db0ee102048df1409ffe7a95ffc563c9b7ab8eb77e4f49a772a72b5ba02aeb";

fn with_a_signing_secret() -> Application {
    app::testing::configure()
        .with_env("STRIPE_WEBHOOK_SECRET", SECRET)
        .create()
}

fn without_a_signing_secret() -> Application {
    app::testing::configure().with_env("STRIPE_WEBHOOK_SECRET", "").create()
}

fn at_the_signed_moment(app: &Application) {
    app.travel_to(Timestamp::from_second(1_700_000_000).expect("a valid moment"));
}

async fn stored_events() -> laravel::Result<u64> {
    db::table("webhook_calls").count().await
}

#[laravel::test(app = with_a_signing_secret)]
async fn an_event_signed_by_stripe_is_kept(app: Application) -> laravel::Result<()> {
    at_the_signed_moment(&app);

    app.post("/api/stripe/webhook")
        .header("Stripe-Signature", SIGNATURE)
        .header("content-type", "application/json")
        .body(BODY)
        .await
        .assert_ok();

    app.assert_database_has("webhook_calls", json!({ "name": "stripe" }))
        .await;

    Ok(())
}

#[laravel::test(app = with_a_signing_secret)]
async fn an_event_that_stripe_sends_twice_is_kept_once(app: Application) -> laravel::Result<()> {
    at_the_signed_moment(&app);

    for _ in 0..2 {
        app.post("/api/stripe/webhook")
            .header("Stripe-Signature", SIGNATURE)
            .header("content-type", "application/json")
            .body(BODY)
            .await
            .assert_ok();
    }

    assert_eq!(stored_events().await?, 1);

    Ok(())
}

#[laravel::test(app = with_a_signing_secret)]
async fn an_event_with_a_wrong_signature_is_refused(app: Application) -> laravel::Result<()> {
    at_the_signed_moment(&app);

    app.post("/api/stripe/webhook")
        .header("Stripe-Signature", SIGNATURE)
        .header("content-type", "application/json")
        .body(BODY.replace("ch_test", "ch_other"))
        .await
        .assert_status(400);
    app.post("/api/stripe/webhook")
        .header("content-type", "application/json")
        .body(BODY)
        .await
        .assert_status(400);

    assert_eq!(stored_events().await?, 0);

    Ok(())
}

#[laravel::test(app = without_a_signing_secret)]
async fn every_event_is_refused_while_no_signing_secret_is_set(app: Application) -> laravel::Result<()> {
    at_the_signed_moment(&app);

    app.post("/api/stripe/webhook")
        .header("Stripe-Signature", SIGNATURE)
        .header("content-type", "application/json")
        .body(BODY)
        .await
        .assert_server_error();

    assert_eq!(stored_events().await?, 0);

    Ok(())
}
