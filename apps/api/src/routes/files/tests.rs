use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, ready};
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::http::StatusCode;
use hyper::body::{Body as HttpBody, Frame};
use rolodex_contracts::{MAX_BODY, MAX_FILE};
use rolodex_core::RecordRepository;
use rolodex_database::operations::migrate;
use rolodex_database::{DbPool, SqlxRecordRepository};
use rsauth::vault::Keys;
use serde_json::{Value, json};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio::time::timeout;
use uuid::Uuid;

use crate::helpers::testing::{Device, TestResponse, app_on, app_on_with, config, seal_file};

fn write(id: Uuid, revision: i64, keys: &Keys, files: &[Uuid]) -> Value {
    let body = json!({ "kid": keys.kid().to_string(), "sealed": "AQID" });
    json!({ "id": id, "revision": revision, "body": body, "files": files })
}

async fn exists(device: &Device, id: Uuid) -> bool {
    device.get(&format!("/api/v1/files/{id}")).await.status == StatusCode::OK
}

async fn upload(device: &Device, keys: &Keys) -> Uuid {
    let id = Uuid::new_v4();
    let stored = device.upload(id, keys, seal_file(keys, id, b"photo")).await;
    assert_eq!(stored.status, StatusCode::NO_CONTENT, "{}", stored.text);
    id
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn a_file_lives_as_long_as_a_record_names_it(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let device = Device::sign_up(&app_on(db).await, "ada").await;
    let keys = device.encrypt().await;
    let (one, two) = (Uuid::new_v4(), Uuid::new_v4());
    let photo = upload(&device, &keys).await;
    let other = upload(&device, &keys).await;
    device.write(&[write(one, 0, &keys, &[photo, other])]).await;
    device.write(&[write(two, 0, &keys, &[])]).await;

    // An edit that keeps one of them.
    device.write(&[write(one, 1, &keys, &[photo])]).await;
    assert!(exists(&device, photo).await);
    assert!(!exists(&device, other).await);
    // A merge moves the photo and deletes where it came from.
    let deletion = json!({ "id": one, "revision": 3, "body": null });
    let merged = device
        .write(&[deletion, write(two, 2, &keys, &[photo])])
        .await;
    assert_eq!(merged.status, StatusCode::OK, "{}", merged.text);
    assert!(exists(&device, photo).await);
    let deletion = json!({ "id": two, "revision": 5, "body": null });
    device.write(&[deletion]).await;
    assert!(!exists(&device, photo).await);
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn a_stored_file_changes_only_with_the_key(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let device = Device::sign_up(&app_on(db).await, "ada").await;
    let keys = device.encrypt().await;
    let id = upload(&device, &keys).await;
    // The answer of an upload can get lost, so it can be sent again.
    let again = device
        .upload(id, &keys, seal_file(&keys, id, b"photo"))
        .await;
    assert_eq!(again.status, StatusCode::NO_CONTENT);
    device
        .write(&[write(Uuid::new_v4(), 0, &keys, &[id])])
        .await;
    let refused = device
        .upload(id, &keys, seal_file(&keys, id, b"other"))
        .await;
    assert_eq!(refused.body["code"], "FILE_EXISTS");

    let fresh = device.rotate(&keys).await;
    let outdated = device.get("/api/v1/outdated").await;
    assert_eq!(outdated.body["files"], json!([{ "id": id }]));
    assert_eq!(outdated.body["records"][0]["revision"], json!(1));
    let old = device
        .upload(id, &keys, seal_file(&keys, id, b"photo"))
        .await;
    assert_eq!(old.body["code"], "ENCRYPTION_KEY_REPLACED");
    let renewed = device
        .upload(id, &fresh, seal_file(&fresh, id, b"photo"))
        .await;
    assert_eq!(renewed.status, StatusCode::NO_CONTENT);
    let outdated = device.get("/api/v1/outdated").await;
    assert_eq!(outdated.body["files"], json!([]));
    assert!(exists(&device, id).await);
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn an_account_has_a_limit(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let mut config = config();
    config.account_storage = 1000;
    let device = Device::sign_up(&app_on_with(db, config).await, "ada").await;
    let keys = device.encrypt().await;
    let id = upload(&device, &keys).await;
    let record = Uuid::new_v4();
    device.write(&[write(record, 0, &keys, &[id])]).await;
    let big = Uuid::new_v4();
    let full = device
        .upload(big, &keys, seal_file(&keys, big, &[7; 1000]))
        .await;
    assert_eq!(full.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(full.body["code"], "STORAGE_FULL");
    assert!(!exists(&device, big).await);
    let deletion = json!({ "id": record, "revision": 1, "body": null });
    assert_eq!(device.write(&[deletion]).await.status, StatusCode::OK);
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn an_abandoned_upload_goes_after_a_day(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let device = Device::sign_up(&app_on(db.clone()).await, "ada").await;
    let keys = device.encrypt().await;
    let kept = upload(&device, &keys).await;
    let abandoned = upload(&device, &keys).await;
    device
        .write(&[write(Uuid::new_v4(), 0, &keys, &[kept])])
        .await;
    let records = SqlxRecordRepository::new(db.clone());
    assert_eq!(records.purge_files().await.expect("purged"), 0);
    sqlx::query("UPDATE files SET stored_at = now() - interval '25 hours'")
        .execute(&db)
        .await
        .expect("aged");
    assert_eq!(records.purge_files().await.expect("purged"), 1);
    assert!(exists(&device, kept).await);
    assert!(!exists(&device, abandoned).await);
}

struct PausedBody {
    started: Option<oneshot::Sender<()>>,
    release: Option<oneshot::Receiver<()>>,
    content: Bytes,
}

impl HttpBody for PausedBody {
    type Data = Bytes;
    type Error = oneshot::error::RecvError;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Self::Error>>> {
        if let Some(started) = self.started.take() {
            started.send(()).expect("reader started");
        }
        let Some(release) = &mut self.release else {
            return Poll::Ready(None);
        };
        let finished = ready!(Pin::new(release).poll(context));
        self.release = None;
        Poll::Ready(Some(
            finished.map(|()| Frame::data(std::mem::take(&mut self.content))),
        ))
    }
}

/// Sends a request that waits before its body.
async fn hold<Sent>(
    content: Vec<u8>,
    send: impl FnOnce(Body) -> Sent,
) -> (oneshot::Sender<()>, JoinHandle<TestResponse>)
where
    Sent: Future<Output = TestResponse> + Send + 'static,
{
    let (release, wait) = oneshot::channel();
    let (started, ready) = oneshot::channel();
    let request = tokio::spawn(send(Body::new(PausedBody {
        started: Some(started),
        release: Some(wait),
        content: Bytes::from(content),
    })));
    timeout(Duration::from_secs(10), ready)
        .await
        .expect("reserves capacity before reading")
        .expect("request reached the body");
    (release, request)
}

async fn hold_upload(
    device: Device,
    keys: Keys,
) -> (oneshot::Sender<()>, JoinHandle<TestResponse>) {
    let id = Uuid::new_v4();
    let content = seal_file(&keys, id, b"photo");
    hold(content, |body| async move {
        device.upload_body(id, &keys, body).await
    })
    .await
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn large_bodies_get_in(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let device = Device::sign_up(&app_on(db).await, "ada").await;
    let keys = device.encrypt().await;
    let id = Uuid::new_v4();
    // More than a guard takes that waits for bodies.
    let large = 3 * 1024 * 1024;
    let photo = seal_file(&keys, id, &vec![7; large]);
    let file = device.upload(id, &keys, photo).await;
    assert_eq!(file.status, StatusCode::NO_CONTENT, "{}", file.text);
    let body = json!({ "kid": keys.kid().to_string(), "sealed": "A".repeat(large) });
    let record = json!({ "id": id, "revision": 0, "body": body, "files": [id] });
    let stored = device.write(&[record]).await;
    assert_eq!(stored.status, StatusCode::OK, "{}", stored.text);

    let too_large = Body::from(vec![b' '; MAX_BODY + 1]);
    let refused = device.send("POST", "/api/v1/records", too_large).await;
    assert_eq!(refused.status, StatusCode::PAYLOAD_TOO_LARGE);
    let refused = device.upload(id, &keys, vec![0; MAX_FILE + 1]).await;
    assert_eq!(refused.status, StatusCode::PAYLOAD_TOO_LARGE);
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn a_request_held_open_changes_nothing_after_its_session_ended(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db).await;
    let lost = Device::sign_up(&app, "ada").await;
    let keys = lost.encrypt().await;
    let phone = Device::sign_in(&app, "ada").await;

    let file = Uuid::new_v4();
    let content = seal_file(&keys, file, b"photo");
    let (device, key) = (lost.clone(), keys.clone());
    let upload = hold(content, |body| async move {
        device.upload_body(file, &key, body).await
    })
    .await;
    let content = json!({ "writes": [write(Uuid::new_v4(), 0, &keys, &[])] });
    let content = content.to_string().into_bytes();
    let record = hold(content, |body| async move {
        lost.send("POST", "/api/v1/records", body).await
    })
    .await;
    let ended = phone
        .call("POST", "/api/auth/sessions/revoke-others", None)
        .await;
    assert!(ended.status.is_success(), "{}", ended.text);
    for (release, request) in [upload, record] {
        release.send(()).expect("the body goes on");
        let refused = request.await.expect("answered");
        assert_eq!(refused.status, StatusCode::UNAUTHORIZED, "{}", refused.text);
    }
    assert!(!exists(&phone, file).await);
    let records = phone.get("/api/v1/records").await;
    assert_eq!(records.body["records"], json!([]));
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn a_key_replaced_during_an_upload_stores_nothing(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let device = Device::sign_up(&app_on(db).await, "ada").await;
    let keys = device.encrypt().await;
    let (release, request) = hold_upload(device.clone(), keys.clone()).await;
    device.rotate(&keys).await;
    release.send(()).expect("the body goes on");
    let refused = request.await.expect("answered");
    assert_eq!(refused.body["code"], "ENCRYPTION_KEY_REPLACED");
    let outdated = device.get("/api/v1/outdated").await;
    assert_eq!(outdated.body["files"], json!([]));
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn uploads_leave_capacity_for_another_account(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db).await;
    let first = Device::sign_up(&app, "ada").await;
    let second = Device::sign_up(&app, "grace").await;
    let keys = first.encrypt().await;
    let other_keys = second.encrypt().await;

    let (release, finishing) = hold_upload(first.clone(), keys.clone()).await;
    let (_hold, cancelled) = hold_upload(first.clone(), keys.clone()).await;
    let extra = Uuid::new_v4();
    let refused = timeout(
        Duration::from_secs(10),
        first.upload(extra, &keys, seal_file(&keys, extra, b"photo")),
    )
    .await
    .expect("responds without waiting");
    assert_eq!(refused.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(refused.body["code"], "UPLOAD_BUSY");
    assert!(!exists(&first, extra).await);

    timeout(Duration::from_secs(10), upload(&second, &other_keys))
        .await
        .expect("the other account can upload");
    cancelled.abort();
    assert!(matches!(cancelled.await, Err(error) if error.is_cancelled()));
    timeout(Duration::from_secs(10), upload(&first, &keys))
        .await
        .expect("cancellation returns the reservation");
    release.send(()).expect("finish the active upload");
    let completed = timeout(Duration::from_secs(10), finishing)
        .await
        .expect("the active upload finishes")
        .expect("request completed");
    assert_eq!(
        completed.status,
        StatusCode::NO_CONTENT,
        "{}",
        completed.text
    );
}
