use std::collections::HashSet;
use std::sync::Arc;

use uuid::Uuid;

use crate::domains::records::entities::{Accepted, Cursor, Outdated, Page, StoredFile, Write};
use crate::domains::records::repository::RecordRepository;
use crate::shared::errors::{DomainError, DomainResult};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Limits {
    /// Most writes at once.
    pub writes: usize,
    /// Most files of one record.
    pub files: usize,
    /// Longest encrypted record, in characters.
    pub record: usize,
    /// Most bytes of one account.
    pub account: u64,
}

pub struct RecordService {
    repository: Arc<dyn RecordRepository>,
    limits: Limits,
}

impl RecordService {
    pub fn new(repository: Arc<dyn RecordRepository>, limits: Limits) -> Self {
        Self { repository, limits }
    }

    pub async fn write(&self, user_id: Uuid, writes: &[Write]) -> DomainResult<Vec<Accepted>> {
        self.check(writes)?;
        self.repository
            .write(user_id, writes, self.limits.account)
            .await
    }

    fn check(&self, writes: &[Write]) -> DomainResult<()> {
        let refuse = |message: String, field: &str| {
            Err(DomainError::validation(message).with_field(field.to_owned()))
        };
        if writes.is_empty() || writes.len() > self.limits.writes {
            let most = self.limits.writes;
            return refuse(format!("Send 1 to {most} writes at once."), "writes");
        }
        let ids: HashSet<Uuid> = writes.iter().map(|write| write.id).collect();
        if ids.len() < writes.len() {
            return refuse("Write each record once.".to_owned(), "writes");
        }
        for (position, write) in writes.iter().enumerate() {
            let field = |name: &str| format!("writes[{position}].{name}");
            let Some(body) = &write.body else {
                if write.revision < 1 || !write.files.is_empty() {
                    let message = "A deletion names a revision and no files.";
                    return refuse(message.to_owned(), &field("revision"));
                }
                continue;
            };
            if write.revision < 0 {
                return refuse("A revision is not negative.".to_owned(), &field("revision"));
            }
            if !is_base64url(&body.text) || body.text.len() > self.limits.record {
                return refuse(
                    "The record is not encrypted.".to_owned(),
                    &field("body.sealed"),
                );
            }
            let files: HashSet<&Uuid> = write.files.iter().collect();
            if files.len() < write.files.len() || files.len() > self.limits.files {
                let most = self.limits.files;
                let message = format!("A record names up to {most} files, each once.");
                return refuse(message, &field("files"));
            }
        }
        Ok(())
    }

    pub async fn list(
        &self,
        user_id: Uuid,
        cursor: Option<Cursor>,
        kid: Option<&str>,
    ) -> DomainResult<Page> {
        self.repository.list(user_id, cursor, kid).await
    }

    pub async fn list_outdated(
        &self,
        user_id: Uuid,
        kid: &str,
        revision: i64,
    ) -> DomainResult<Outdated> {
        self.repository.list_outdated(user_id, kid, revision).await
    }

    pub async fn save_file(&self, user_id: Uuid, id: Uuid, file: &StoredFile) -> DomainResult<()> {
        // What RSAuth writes in front of every encrypted file.
        if !file.content.starts_with(b"RSF1") {
            return Err(DomainError::validation("The file is not encrypted."));
        }
        self.repository
            .save_file(user_id, id, file, self.limits.account)
            .await
    }

    pub async fn find_file(&self, user_id: Uuid, id: Uuid) -> DomainResult<StoredFile> {
        self.repository
            .find_file(user_id, id)
            .await?
            .ok_or_else(|| DomainError::not_found("File", id.to_string()))
    }

    pub async fn purge_files(&self) -> DomainResult<u64> {
        self.repository.purge_files().await
    }
}

fn is_base64url(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}
