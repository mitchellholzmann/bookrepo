use laravel::testing::prelude::*;

#[laravel::test]
async fn the_about_page_shows_laravels_version(app: Application) {
    app.get("/about")
        .await
        .assert_ok()
        .assert_inertia()
        .component("About")
        .equals("laravelVersion", laravel::VERSION);
}
