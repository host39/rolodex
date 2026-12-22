use async_trait::async_trait;
use rolodex_core::{
    Accepted, Cursor, DomainError, DomainResult, Outdated, Page, Record, RecordRepository, Sealed,
    StoredFile, Write,
};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use crate::types::DbPool;

/// Most records of one answer, which ends earlier once it has [`PAGE_LENGTH`] characters.
const PAGE_RECORDS: i64 = 1000;
const PAGE_LENGTH: i64 = 8 * 1024 * 1024;
/// Most files in one list of what is outdated.
const OUTDATED_FILES: i64 = 100;

pub struct SqlxRecordRepository {
    pool: DbPool,
}

impl SqlxRecordRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
}

#[derive(FromRow)]
struct Row {
    id: Uuid,
    revision: i64,
    kid: Option<String>,
    sealed: Option<String>,
}

impl From<Row> for Record {
    fn from(row: Row) -> Self {
        Self {
            id: row.id,
            revision: row.revision,
            body: row
                .kid
                .zip(row.sealed)
                .map(|(kid, text)| Sealed { kid, text }),
        }
    }
}

fn failed(key: &'static str) -> impl Fn(sqlx::Error) -> DomainError {
    move |error| DomainError::internal(key, error)
}

const WRITE_FAILED: &str = "database.records.write.failed";
const LIST_FAILED: &str = "database.records.list.failed";
const SAVE_FAILED: &str = "database.files.save.failed";

#[async_trait]
impl RecordRepository for SqlxRecordRepository {
    async fn write(
        &self,
        user_id: Uuid,
        writes: &[Write],
        quota: u64,
    ) -> DomainResult<Vec<Accepted>> {
        let mut transaction = self.pool.begin().await.map_err(failed(WRITE_FAILED))?;
        let mut history = lock_history(&mut transaction, user_id)
            .await
            .map_err(failed(WRITE_FAILED))?;
        let mut accepted = Vec::with_capacity(writes.len());
        for write in writes {
            history.revision += 1;
            replace_record(&mut transaction, user_id, write, history.revision).await?;
            accepted.push(Accepted {
                id: write.id,
                revision: history.revision,
            });
        }
        // A merge moves a file from one record to another, so this looks at the files at the end.
        let written: Vec<Uuid> = writes.iter().map(|write| write.id).collect();
        let before = unlink_files(&mut transaction, user_id, &written).await?;
        for write in writes {
            link_files(&mut transaction, user_id, write).await?;
        }
        sqlx::query(
            "DELETE FROM files WHERE user_id = $1 AND id = ANY($2) AND NOT EXISTS (
               SELECT 1 FROM record_files AS link
               WHERE link.user_id = files.user_id AND link.file_id = files.id
             )",
        )
        .bind(user_id)
        .bind(before)
        .execute(&mut *transaction)
        .await
        .map_err(failed(WRITE_FAILED))?;
        sqlx::query("UPDATE histories SET revision = $2 WHERE user_id = $1")
            .bind(user_id)
            .bind(history.revision)
            .execute(&mut *transaction)
            .await
            .map_err(failed(WRITE_FAILED))?;
        // Deleting has to work in a full account.
        if writes.iter().any(|write| write.body.is_some()) {
            check_quota(&mut transaction, user_id, quota).await?;
        }
        transaction.commit().await.map_err(failed(WRITE_FAILED))?;
        Ok(accepted)
    }

    async fn list(
        &self,
        user_id: Uuid,
        cursor: Option<Cursor>,
        kid: Option<&str>,
    ) -> DomainResult<Page> {
        let mut transaction = self.pool.begin().await.map_err(failed(LIST_FAILED))?;
        let latest = lock_history(&mut transaction, user_id)
            .await
            .map_err(failed(LIST_FAILED))?;
        let seen = find_seen(cursor, latest)?;
        let records: Vec<Record> = sqlx::query_as::<_, Row>(
            "SELECT id, revision, kid, sealed FROM (
               SELECT *, sum(octet_length(sealed)) OVER (
                 ORDER BY revision ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING
               ) AS before
               FROM (
                 SELECT id, revision, kid, sealed FROM records
                 WHERE user_id = $1 AND revision > $2 ORDER BY revision LIMIT $3
               ) AS candidates
             ) AS page
             WHERE coalesce(before, 0) < $4 ORDER BY revision",
        )
        .bind(user_id)
        .bind(seen)
        .bind(PAGE_RECORDS)
        .bind(PAGE_LENGTH)
        .fetch_all(&mut *transaction)
        .await
        .map_err(failed(LIST_FAILED))?
        .into_iter()
        .map(Record::from)
        .collect();
        // The latest revision always is one of a record, so the last page ends with it.
        let reached = records.last().map_or(seen, |record| record.revision);
        let outdated = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM records WHERE user_id = $1 AND kid <> $2)
                 OR EXISTS (SELECT 1 FROM files WHERE user_id = $1 AND kid <> $2)",
        )
        .bind(user_id)
        .bind(kid)
        .fetch_one(&mut *transaction)
        .await
        .map(|outdated: Option<bool>| outdated.unwrap_or(false))
        .map_err(failed(LIST_FAILED))?;
        transaction.commit().await.map_err(failed(LIST_FAILED))?;
        Ok(Page {
            cursor: Cursor {
                history: latest.history,
                revision: reached,
            },
            records,
            more: reached < latest.revision,
            outdated,
        })
    }

    async fn list_outdated(
        &self,
        user_id: Uuid,
        kid: &str,
        revision: i64,
    ) -> DomainResult<Outdated> {
        const FAILED: &str = "database.records.list-outdated.failed";
        let records = sqlx::query_as::<_, Row>(
            "SELECT id, revision, kid, sealed FROM records
             WHERE user_id = $1 AND kid <> $2 AND revision > $3 ORDER BY revision LIMIT 100",
        )
        .bind(user_id)
        .bind(kid)
        .bind(revision)
        .fetch_all(&self.pool)
        .await
        .map_err(failed(FAILED))?;
        let files = sqlx::query_scalar(
            "SELECT id FROM files WHERE user_id = $1 AND kid <> $2 ORDER BY id LIMIT $3",
        )
        .bind(user_id)
        .bind(kid)
        .bind(OUTDATED_FILES)
        .fetch_all(&self.pool)
        .await
        .map_err(failed(FAILED))?;
        Ok(Outdated {
            records: records.into_iter().map(Record::from).collect(),
            files,
        })
    }

    async fn save_file(
        &self,
        user_id: Uuid,
        id: Uuid,
        file: &StoredFile,
        quota: u64,
    ) -> DomainResult<()> {
        let mut transaction = self.pool.begin().await.map_err(failed(SAVE_FAILED))?;
        lock_history(&mut transaction, user_id)
            .await
            .map_err(failed(SAVE_FAILED))?;
        let stored = sqlx::query(
            "INSERT INTO files (user_id, id, kid, content) VALUES ($1, $2, $3, $4)
             ON CONFLICT (user_id, id) DO UPDATE
             SET kid = excluded.kid, content = excluded.content, stored_at = now()
             WHERE files.kid <> excluded.kid OR NOT EXISTS (
               SELECT 1 FROM record_files AS link
               WHERE link.user_id = files.user_id AND link.file_id = files.id
             )",
        )
        .bind(user_id)
        .bind(id)
        .bind(&file.kid)
        .bind(&file.content)
        .execute(&mut *transaction)
        .await
        .map_err(failed(SAVE_FAILED))?
        .rows_affected();
        if stored == 0 {
            return Err(DomainError::conflict(
                "This file is stored already.",
                "FILE_EXISTS",
            ));
        }
        check_quota(&mut transaction, user_id, quota).await?;
        transaction.commit().await.map_err(failed(SAVE_FAILED))
    }

    async fn find_file(&self, user_id: Uuid, id: Uuid) -> DomainResult<Option<StoredFile>> {
        let row: Option<(String, Vec<u8>)> =
            sqlx::query_as("SELECT kid, content FROM files WHERE user_id = $1 AND id = $2")
                .bind(user_id)
                .bind(id)
                .fetch_optional(&self.pool)
                .await
                .map_err(failed("database.files.find.failed"))?;
        Ok(row.map(|(kid, content)| StoredFile { kid, content }))
    }

    async fn purge_files(&self) -> DomainResult<u64> {
        let deleted = sqlx::query(
            "DELETE FROM files WHERE stored_at < now() - interval '1 day' AND NOT EXISTS (
               SELECT 1 FROM record_files AS link
               WHERE link.user_id = files.user_id AND link.file_id = files.id
             )",
        )
        .execute(&self.pool)
        .await
        .map_err(failed("database.files.purge.failed"))?;
        Ok(deleted.rows_affected())
    }
}

/// The revision that a device has read up to.
fn find_seen(cursor: Option<Cursor>, latest: Cursor) -> DomainResult<i64> {
    match cursor {
        None => Ok(0),
        Some(cursor)
            if cursor.history == latest.history
                && (0..=latest.revision).contains(&cursor.revision) =>
        {
            Ok(cursor.revision)
        }
        Some(_) => Err(DomainError::conflict(
            "The records on this server start over. Read them again without a cursor.",
            "CURSOR_UNKNOWN",
        )),
    }
}

/// Makes other changes of the account wait until the transaction ends.
async fn lock_history(connection: &mut PgConnection, user_id: Uuid) -> sqlx::Result<Cursor> {
    let (history, revision) = sqlx::query_as(
        "INSERT INTO histories (user_id) VALUES ($1)
         ON CONFLICT (user_id) DO UPDATE SET revision = histories.revision
         RETURNING id, revision",
    )
    .bind(user_id)
    .fetch_one(connection)
    .await?;
    Ok(Cursor { history, revision })
}

async fn replace_record(
    connection: &mut PgConnection,
    user_id: Uuid,
    write: &Write,
    revision: i64,
) -> DomainResult<()> {
    let (kid, sealed) = write.body.as_ref().map_or((None, None), |body| {
        (Some(body.kid.as_str()), Some(body.text.as_str()))
    });
    let query = if write.revision == 0 {
        "INSERT INTO records (user_id, id, revision, kid, sealed) VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT DO NOTHING"
    } else {
        "UPDATE records SET revision = $3, kid = $4, sealed = $5, stored_at = now()
         WHERE user_id = $1 AND id = $2 AND revision = $6 AND sealed IS NOT NULL"
    };
    let mut query = sqlx::query(query)
        .bind(user_id)
        .bind(write.id)
        .bind(revision)
        .bind(kid)
        .bind(sealed);
    if write.revision != 0 {
        query = query.bind(write.revision);
    }
    let changed = query
        .execute(connection)
        .await
        .map_err(failed(WRITE_FAILED))?
        .rows_affected();
    if changed == 1 {
        return Ok(());
    }
    Err(DomainError::conflict(
        "Another device changed this meanwhile.",
        "RECORD_CHANGED",
    ))
}

/// Returns the files that the records had.
async fn unlink_files(
    connection: &mut PgConnection,
    user_id: Uuid,
    record_ids: &[Uuid],
) -> DomainResult<Vec<Uuid>> {
    sqlx::query_scalar(
        "DELETE FROM record_files WHERE user_id = $1 AND record_id = ANY($2) RETURNING file_id",
    )
    .bind(user_id)
    .bind(record_ids)
    .fetch_all(connection)
    .await
    .map_err(failed(WRITE_FAILED))
}

async fn link_files(
    connection: &mut PgConnection,
    user_id: Uuid,
    write: &Write,
) -> DomainResult<()> {
    if write.files.is_empty() {
        return Ok(());
    }
    let linked = sqlx::query(
        "INSERT INTO record_files (user_id, record_id, file_id)
         SELECT $1, $2, id FROM files WHERE user_id = $1 AND id = ANY($3)",
    )
    .bind(user_id)
    .bind(write.id)
    .bind(&write.files)
    .execute(connection)
    .await
    .map_err(failed(WRITE_FAILED))?
    .rows_affected();
    if linked == write.files.len() as u64 {
        return Ok(());
    }
    Err(DomainError::conflict(
        "A photo or file is not on the server. Add it again.",
        "FILE_MISSING",
    ))
}

async fn check_quota(connection: &mut PgConnection, user_id: Uuid, quota: u64) -> DomainResult<()> {
    let used: i64 = sqlx::query_scalar(
        "SELECT (SELECT coalesce(sum(size), 0) FROM files WHERE user_id = $1)::bigint
              + (SELECT coalesce(sum(octet_length(sealed)), 0) FROM records WHERE user_id = $1)::bigint",
    )
    .bind(user_id)
    .fetch_one(connection)
    .await
    .map_err(failed("database.records.check-quota.failed"))?;
    if used as u64 <= quota {
        return Ok(());
    }
    Err(DomainError::business_rule(
        "The storage of this account is full.",
        "STORAGE_FULL",
    ))
}
