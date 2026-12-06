use laravel::db::{self, AnyTransaction, col};

// Chapters that came out before followers got emails are old news, so no
// email goes out for them.
pub async fn migrate(_tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    db::table("chapters")
        .filter(col("published_at").le(laravel::now().timestamp()))
        .update(db::values! { announced_at: col("published_at") })
        .await?;

    Ok(())
}
