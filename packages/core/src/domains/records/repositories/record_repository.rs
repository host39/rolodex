use async_trait::async_trait;
use uuid::Uuid;

use crate::domains::records::entities::{Record, RecordVersion};
use crate::shared::errors::DomainResult;

/// Storage of records. Every change names the revision it replaces and happens atomically.
#[async_trait]
pub trait RecordRepository: Send + Sync {
    /// The next records after `after`, in ascending order of id, one page at most.
    async fn list(&self, after: Option<Uuid>) -> DomainResult<Vec<RecordVersion>>;

    async fn get(&self, id: Uuid) -> DomainResult<Option<Record>>;

    /// Stores revision 1. `None` when the record already exists.
    async fn insert(&self, id: Uuid, ciphertext: &[u8]) -> DomainResult<Option<i64>>;

    /// Stores the next revision. `None` when `revision` is not the current one.
    async fn replace(
        &self,
        id: Uuid,
        revision: i64,
        ciphertext: &[u8],
    ) -> DomainResult<Option<i64>>;

    /// `false` when `revision` is not the current one.
    async fn delete(&self, id: Uuid, revision: i64) -> DomainResult<bool>;
}
