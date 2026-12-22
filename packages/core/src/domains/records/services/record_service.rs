use std::sync::Arc;

use uuid::Uuid;

use crate::domains::records::entities::{ExpectedRevision, MIN_CIPHERTEXT, Record, RecordVersion};
use crate::domains::records::repositories::RecordRepository;
use crate::shared::errors::{DomainError, DomainResult};

/// Use cases of the vault. A record is only created at revision zero and only changed or removed
/// at its current revision.
#[derive(Clone)]
pub struct RecordService {
    records: Arc<dyn RecordRepository>,
}

impl RecordService {
    pub fn new(records: Arc<dyn RecordRepository>) -> Self {
        Self { records }
    }

    pub async fn list(&self, after: Option<Uuid>) -> DomainResult<Vec<RecordVersion>> {
        self.records.list(after).await
    }

    pub async fn get(&self, id: Uuid) -> DomainResult<Option<Record>> {
        self.records.get(id).await
    }

    /// The new revision, or `None` when `expected` is stale.
    pub async fn write(
        &self,
        id: Uuid,
        expected: ExpectedRevision,
        ciphertext: &[u8],
    ) -> DomainResult<Option<i64>> {
        if ciphertext.len() < MIN_CIPHERTEXT {
            return Err(DomainError::validation("The record is too short."));
        }
        if expected.is_new() {
            self.records.insert(id, ciphertext).await
        } else {
            self.records.replace(id, expected.value(), ciphertext).await
        }
    }

    /// `false` when `expected` is stale or the record is gone.
    pub async fn delete(&self, id: Uuid, expected: ExpectedRevision) -> DomainResult<bool> {
        self.records.delete(id, expected.value()).await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;

    use super::*;

    /// Records which storage operation the service chose.
    #[derive(Default)]
    struct Calls(Mutex<Vec<String>>);

    impl Calls {
        fn push(&self, call: String) {
            self.0.lock().expect("lock").push(call);
        }
    }

    #[async_trait]
    impl RecordRepository for Calls {
        async fn list(&self, _: Option<Uuid>) -> DomainResult<Vec<RecordVersion>> {
            Ok(Vec::new())
        }

        async fn get(&self, _: Uuid) -> DomainResult<Option<Record>> {
            Ok(None)
        }

        async fn insert(&self, _: Uuid, _: &[u8]) -> DomainResult<Option<i64>> {
            self.push("insert".to_owned());
            Ok(Some(1))
        }

        async fn replace(&self, _: Uuid, revision: i64, _: &[u8]) -> DomainResult<Option<i64>> {
            self.push(format!("replace {revision}"));
            Ok(None)
        }

        async fn delete(&self, _: Uuid, revision: i64) -> DomainResult<bool> {
            self.push(format!("delete {revision}"));
            Ok(true)
        }
    }

    fn revision(text: &str) -> ExpectedRevision {
        ExpectedRevision::parse(text).expect("canonical")
    }

    #[tokio::test]
    async fn creates_only_at_revision_zero() {
        let calls = Arc::new(Calls::default());
        let service = RecordService::new(calls.clone());
        let bytes = [0; MIN_CIPHERTEXT];
        let created = service.write(Uuid::nil(), revision("0"), &bytes).await;
        assert_eq!(created.expect("stored"), Some(1));
        let stale = service.write(Uuid::nil(), revision("3"), &bytes).await;
        assert_eq!(stale.expect("answered"), None);
        assert!(
            service
                .delete(Uuid::nil(), revision("2"))
                .await
                .expect("answered")
        );
        assert_eq!(
            *calls.0.lock().expect("lock"),
            ["insert", "replace 3", "delete 2"]
        );
    }

    #[tokio::test]
    async fn refuses_short_records_before_storage() {
        let calls = Arc::new(Calls::default());
        let service = RecordService::new(calls.clone());
        let result = service
            .write(Uuid::nil(), revision("0"), &[0; MIN_CIPHERTEXT - 1])
            .await;
        assert!(matches!(result, Err(DomainError::Validation { .. })));
        assert!(calls.0.lock().expect("lock").is_empty());
    }
}
