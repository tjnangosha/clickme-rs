use sqlx::PgPool;

/// Atomically increment the global click counter by `count`.
/// A single UPDATE is safe here because Postgres guarantees atomicity
/// on a single-row update — no lost writes even under concurrent flushes.
pub async fn increment_clicks(pool: &PgPool, count: u64) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE clicks SET total = total + $1 WHERE id = 'global'",
        count as i64
    )
    .execute(pool)
    .await?;

    Ok(())
}

/// Fetch the current confirmed total from the DB.
pub async fn get_total(pool: &PgPool) -> Result<i64, sqlx::Error> {
    let row = sqlx::query!("SELECT total FROM clicks WHERE id = 'global'")
        .fetch_one(pool)
        .await?;

    Ok(row.total)
}