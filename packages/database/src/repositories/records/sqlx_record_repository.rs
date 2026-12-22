use async_trait::async_trait;
use rolodex_core::{DomainError, DomainResult, Record, RecordRepository, RecordVersion};
use uuid::Uuid;

use crate::types::DbPool;

pub struct SqlxRecordRepository {
    pool: DbPool,
}

impl SqlxRecordRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl RecordRepository for SqlxRecordRepository {
    async fn list(&self, after: Option<Uuid>) -> DomainResult<Vec<RecordVersion>> {
        let rows: Vec<(Uuid, i64)> = sqlx::query_as(
            "SELECT id, revision FROM records
            WHERE $1::uuid IS NULL OR id > $1 ORDER BY id LIMIT 100",
        )
        .bind(after)
        .fetch_all(&self.pool)
        .await
        .map_err(|error| DomainError::internal("database.records.list.failed", error))?;
        Ok(rows
            .into_iter()
            .map(|(id, revision)| RecordVersion { id, revision })
            .collect())
    }

    async fn get(&self, id: Uuid) -> DomainResult<Option<Record>> {
        let row: Option<(i64, Vec<u8>)> =
            sqlx::query_as("SELECT revision, ciphertext FROM records WHERE id = $1")
                .bind(id)
                .fetch_optional(&self.pool)
                .await
                .map_err(|error| DomainError::internal("database.records.get.failed", error))?;
        Ok(row.map(|(revision, ciphertext)| Record {
            revision,
            ciphertext,
        }))
    }

    async fn insert(&self, id: Uuid, ciphertext: &[u8]) -> DomainResult<Option<i64>> {
        sqlx::query_scalar(
            "INSERT INTO records (id, ciphertext, revision) VALUES ($1, $2, 1)
            ON CONFLICT DO NOTHING RETURNING revision",
        )
        .bind(id)
        .bind(ciphertext)
        .fetch_optional(&self.pool)
        .await
        .map_err(|error| DomainError::internal("database.records.insert.failed", error))
    }

    async fn replace(
        &self,
        id: Uuid,
        revision: i64,
        ciphertext: &[u8],
    ) -> DomainResult<Option<i64>> {
        sqlx::query_scalar(
            "UPDATE records SET ciphertext = $2, revision = revision + 1
            WHERE id = $1 AND revision = $3 RETURNING revision",
        )
        .bind(id)
        .bind(ciphertext)
        .bind(revision)
        .fetch_optional(&self.pool)
        .await
        .map_err(|error| DomainError::internal("database.records.update.failed", error))
    }

    async fn delete(&self, id: Uuid, revision: i64) -> DomainResult<bool> {
        let result = sqlx::query("DELETE FROM records WHERE id = $1 AND revision = $2")
            .bind(id)
            .bind(revision)
            .execute(&self.pool)
            .await
            .map_err(|error| DomainError::internal("database.records.delete.failed", error))?;
        Ok(result.rows_affected() == 1)
    }
}
