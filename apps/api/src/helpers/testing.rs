//! Helpers for colocated route tests.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use rolodex_core::{DomainError, DomainResult, Record, RecordRepository, RecordVersion};
use rolodex_database::DbConfig;
use serde_json::Value;
use tower::ServiceExt;
use uuid::Uuid;

use crate::{AppDependencies, create_app};

pub const TOKEN: &str = "0123456789abcdef0123456789abcdef";

/// Records kept in memory, with the same revision checks as the SQL ones.
#[derive(Default)]
pub struct MemoryRecords(Mutex<BTreeMap<Uuid, Record>>);

impl MemoryRecords {
    fn records(&self) -> std::sync::MutexGuard<'_, BTreeMap<Uuid, Record>> {
        self.0.lock().expect("lock")
    }
}

#[async_trait]
impl RecordRepository for MemoryRecords {
    async fn list(&self, after: Option<Uuid>) -> DomainResult<Vec<RecordVersion>> {
        let records = self.records();
        Ok(records
            .iter()
            .filter(|(id, _)| after.is_none_or(|last| **id > last))
            .map(|(id, record)| RecordVersion {
                id: *id,
                revision: record.revision,
            })
            .collect())
    }

    async fn get(&self, id: Uuid) -> DomainResult<Option<Record>> {
        Ok(self.records().get(&id).cloned())
    }

    async fn insert(&self, id: Uuid, ciphertext: &[u8]) -> DomainResult<Option<i64>> {
        let mut records = self.records();
        if records.contains_key(&id) {
            return Ok(None);
        }
        let record = Record {
            revision: 1,
            ciphertext: ciphertext.to_vec(),
        };
        records.insert(id, record);
        Ok(Some(1))
    }

    async fn replace(
        &self,
        id: Uuid,
        revision: i64,
        ciphertext: &[u8],
    ) -> DomainResult<Option<i64>> {
        let mut records = self.records();
        let Some(record) = records
            .get_mut(&id)
            .filter(|record| record.revision == revision)
        else {
            return Ok(None);
        };
        record.revision += 1;
        record.ciphertext = ciphertext.to_vec();
        Ok(Some(record.revision))
    }

    async fn delete(&self, id: Uuid, revision: i64) -> DomainResult<bool> {
        let mut records = self.records();
        let current = records
            .get(&id)
            .is_some_and(|record| record.revision == revision);
        if current {
            records.remove(&id);
        }
        Ok(current)
    }
}

/// Storage that always fails.
pub struct FailingRecords;

fn failed() -> DomainError {
    DomainError::internal("database.records.test.failed", "secret detail")
}

#[async_trait]
impl RecordRepository for FailingRecords {
    async fn list(&self, _: Option<Uuid>) -> DomainResult<Vec<RecordVersion>> {
        Err(failed())
    }

    async fn get(&self, _: Uuid) -> DomainResult<Option<Record>> {
        Err(failed())
    }

    async fn insert(&self, _: Uuid, _: &[u8]) -> DomainResult<Option<i64>> {
        Err(failed())
    }

    async fn replace(&self, _: Uuid, _: i64, _: &[u8]) -> DomainResult<Option<i64>> {
        Err(failed())
    }

    async fn delete(&self, _: Uuid, _: i64) -> DomainResult<bool> {
        Err(failed())
    }
}

pub fn app_with(db: &DbConfig, records: Arc<dyn RecordRepository>) -> Router {
    create_app(AppDependencies {
        token: TOKEN.to_owned(),
        db: rolodex_database::create_pool(db).expect("valid URL"),
        records,
    })
}

/// An app whose database is unreachable (port 1), so readiness reports it down.
pub fn app_over(records: Arc<dyn RecordRepository>) -> Router {
    let db = DbConfig {
        url: "postgres://postgres@127.0.0.1:1/test".to_owned(),
        pool_max: 1,
        connection_timeout: Duration::from_millis(500),
    };
    app_with(&db, records)
}

pub fn app() -> Router {
    app_over(Arc::new(MemoryRecords::default()))
}

pub struct TestResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Bytes,
}

impl TestResponse {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).expect("JSON body")
    }
}

pub async fn send(app: Router, request: Request<Body>) -> TestResponse {
    let response = app.oneshot(request).await.expect("infallible router");
    let status = response.status();
    let headers = response.headers().clone();
    let body = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    TestResponse {
        status,
        headers,
        body,
    }
}

pub async fn get(app: Router, uri: &str) -> TestResponse {
    let request = Request::builder()
        .uri(uri)
        .body(Body::empty())
        .expect("request");
    send(app, request).await
}
