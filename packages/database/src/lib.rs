use sqlx::{Error, PgPool, migrate::Migrator};
use uuid::Uuid;

static MIGRATIONS: Migrator = sqlx::migrate!();

pub async fn prepare(pool: &PgPool, apply: bool) -> Result<(), Error> {
    if apply {
        MIGRATIONS.run(pool).await?;
    }
    let applied = sqlx::query_as::<_, (i64, Vec<u8>, bool)>(
        "SELECT version, checksum, success FROM _sqlx_migrations ORDER BY version",
    )
    .fetch_all(pool)
    .await?;
    let expected = MIGRATIONS
        .iter()
        .filter(|step| !step.migration_type.is_down_migration())
        .map(|step| (step.version, step.checksum.to_vec(), true));
    if !expected.eq(applied) {
        return Err(Error::Protocol("Unexpected migration history".into()));
    }
    ready(pool).await
}

pub async fn ready(pool: &PgPool) -> Result<(), Error> {
    sqlx::query("SELECT revision, id, ciphertext FROM records LIMIT 0")
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn list(pool: &PgPool, after: Option<Uuid>) -> Result<Vec<Uuid>, Error> {
    sqlx::query_scalar(
        "SELECT id FROM records WHERE $1::uuid IS NULL OR id > $1 ORDER BY id LIMIT 100",
    )
    .bind(after)
    .fetch_all(pool)
    .await
}

pub async fn read(pool: &PgPool, id: Uuid) -> Result<Option<(i64, Vec<u8>)>, Error> {
    sqlx::query_as("SELECT revision,ciphertext FROM records WHERE id=$1")
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn delete(pool: &PgPool, id: Uuid, expected: i64) -> Result<bool, Error> {
    let result = sqlx::query("DELETE FROM records WHERE id=$1 AND revision=$2")
        .bind(id)
        .bind(expected)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn write(
    pool: &PgPool,
    id: Uuid,
    expected: i64,
    bytes: &[u8],
) -> Result<Option<i64>, Error> {
    if expected == 0 {
        sqlx::query_scalar(
            "INSERT INTO records (id,ciphertext,revision) VALUES ($1,$2,1)
            ON CONFLICT DO NOTHING RETURNING revision",
        )
        .bind(id)
        .bind(bytes)
        .fetch_optional(pool)
        .await
    } else {
        sqlx::query_scalar(
            "UPDATE records SET ciphertext=$2, revision=revision+1
            WHERE id=$1 AND revision=$3 RETURNING revision",
        )
        .bind(id)
        .bind(bytes)
        .bind(expected)
        .fetch_optional(pool)
        .await
    }
}
