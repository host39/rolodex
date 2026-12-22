use async_trait::async_trait;
use uuid::Uuid;

use crate::domains::records::entities::{Accepted, Cursor, Outdated, Page, StoredFile, Write};
use crate::shared::errors::DomainResult;

/// Storage of records and files. Every call sees one account only, and the changes of an account
/// happen one after the other.
#[async_trait]
pub trait RecordRepository: Send + Sync {
    /// Stores all of the writes or none, each with a revision of its own. Fails with
    /// `RECORD_CHANGED` when one replaces another revision than the current one, with
    /// `FILE_MISSING` when a named file is not there, and with `STORAGE_FULL` above `quota` bytes.
    ///
    /// Files that no record names anymore because of this are deleted.
    async fn write(
        &self,
        user_id: Uuid,
        writes: &[Write],
        quota: u64,
    ) -> DomainResult<Vec<Accepted>>;

    /// Changes after `cursor`. `kid` names the current key.
    async fn list(
        &self,
        user_id: Uuid,
        cursor: Option<Cursor>,
        kid: Option<&str>,
    ) -> DomainResult<Page>;

    /// Records after a revision, and any files, that `kid` did not encrypt.
    async fn list_outdated(
        &self,
        user_id: Uuid,
        kid: &str,
        revision: i64,
    ) -> DomainResult<Outdated>;

    /// Stores a file that no record names yet, or replaces one that another key encrypted. Fails
    /// with `FILE_EXISTS` for any other file, and with `STORAGE_FULL` above `quota` bytes.
    async fn save_file(
        &self,
        user_id: Uuid,
        id: Uuid,
        file: &StoredFile,
        quota: u64,
    ) -> DomainResult<()>;

    async fn find_file(&self, user_id: Uuid, id: Uuid) -> DomainResult<Option<StoredFile>>;

    /// Deletes files that were uploaded a day ago and never became part of a record.
    async fn purge_files(&self) -> DomainResult<u64>;
}
