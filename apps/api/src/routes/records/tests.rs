//! What devices and accounts see through the whole app, on a real database.

use axum::http::StatusCode;
use rolodex_database::DbPool;
use rolodex_database::operations::migrate;
use rsauth::vault::{Envelope, Keys, OsRandom};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::helpers::testing::{Device, app, app_on, get, seal_file};

fn write(id: Uuid, revision: i64, keys: &Keys, files: &[Uuid]) -> Value {
    let body: Envelope = keys
        .seal_value(
            &mut OsRandom,
            "rolodex/record/v1",
            "contact",
            &id.to_string(),
            &json!({ "name": "Ada" }),
        )
        .expect("sealed");
    json!({ "id": id, "revision": revision, "body": body, "files": files })
}

fn deletion(id: Uuid, revision: i64) -> Value {
    json!({ "id": id, "revision": revision, "body": null })
}

async fn list(device: &Device, cursor: Option<&str>) -> Value {
    let query = cursor.map_or_else(String::new, |cursor| format!("?cursor={cursor}"));
    let answer = device.get(&format!("/api/v1/records{query}")).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.text);
    answer.body
}

#[tokio::test]
async fn records_need_an_account() {
    for uri in [
        "/api/v1/records",
        "/api/v1/outdated",
        "/api/v1/files/018f0000-0000-7000-8000-000000000000",
    ] {
        let response = get(app().await, uri).await;
        assert_eq!(response.status, StatusCode::UNAUTHORIZED, "{uri}");
    }
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn devices_read_only_what_changed(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db).await;
    let laptop = Device::sign_up(&app, "ada").await;
    let keys = laptop.encrypt().await;
    let (one, two) = (Uuid::new_v4(), Uuid::new_v4());
    let stored = laptop
        .write(&[write(one, 0, &keys, &[]), write(two, 0, &keys, &[])])
        .await;
    assert_eq!(stored.status, StatusCode::OK, "{}", stored.text);
    assert_eq!(
        stored.body["accepted"],
        json!([{ "id": one, "revision": 1 }, { "id": two, "revision": 2 }])
    );

    let phone = Device::sign_in(&app, "ada").await;
    let first = list(&phone, None).await;
    assert_eq!(first["records"].as_array().map(Vec::len), Some(2));
    assert_eq!(first["more"], json!(false));
    assert_eq!(first["outdated"], json!(false));
    let cursor = first["cursor"].as_str();
    assert_eq!(list(&phone, cursor).await["records"], json!([]));

    let changed = laptop.write(&[deletion(one, 1)]).await;
    assert_eq!(changed.status, StatusCode::OK, "{}", changed.text);
    assert_eq!(
        list(&phone, cursor).await["records"],
        json!([{ "id": one, "revision": 3, "body": null }])
    );
    let unknown = phone
        .get("/api/v1/records?cursor=00000000000000000000000000000000.1")
        .await;
    assert_eq!(unknown.status, StatusCode::CONFLICT);
    assert_eq!(unknown.body["code"], "CURSOR_UNKNOWN");
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn a_stale_write_stores_nothing(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db).await;
    let device = Device::sign_up(&app, "ada").await;
    let keys = device.encrypt().await;
    let (one, two) = (Uuid::new_v4(), Uuid::new_v4());
    device.write(&[write(one, 0, &keys, &[])]).await;
    for stale in [
        write(one, 0, &keys, &[]),
        write(one, 7, &keys, &[]),
        deletion(one, 7),
    ] {
        let refused = device.write(&[write(two, 0, &keys, &[]), stale]).await;
        assert_eq!(refused.status, StatusCode::CONFLICT);
        assert_eq!(refused.body["code"], "RECORD_CHANGED");
    }
    let records = list(&device, None).await;
    assert_eq!(records["records"].as_array().map(Vec::len), Some(1));
    // A deleted record stays deleted.
    device.write(&[deletion(one, 1)]).await;
    let refused = device.write(&[write(one, 2, &keys, &[])]).await;
    assert_eq!(refused.body["code"], "RECORD_CHANGED");
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn accounts_do_not_reach_each_other(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db).await;
    let ada = Device::sign_up(&app, "ada").await;
    let ada_keys = ada.encrypt().await;
    let (record, file) = (Uuid::new_v4(), Uuid::new_v4());
    let content = seal_file(&ada_keys, file, b"photo");
    ada.upload(file, &ada_keys, content).await;
    ada.write(&[write(record, 0, &ada_keys, &[file])]).await;

    let bob = Device::sign_up(&app, "bob").await;
    let bob_keys = bob.encrypt().await;
    assert_eq!(list(&bob, None).await["records"], json!([]));
    let read = bob.get(&format!("/api/v1/files/{file}")).await;
    assert_eq!(read.status, StatusCode::NOT_FOUND);
    let changed = bob.write(&[deletion(record, 1)]).await;
    assert_eq!(changed.body["code"], "RECORD_CHANGED");
    let borrowed = bob
        .write(&[write(Uuid::new_v4(), 0, &bob_keys, &[file])])
        .await;
    assert_eq!(borrowed.body["code"], "FILE_MISSING");
    // The same ids are free in another account, so nothing tells that they are taken.
    let same = bob.write(&[write(record, 0, &bob_keys, &[])]).await;
    assert_eq!(same.status, StatusCode::OK, "{}", same.text);
    let ada_records = list(&ada, None).await;
    assert_eq!(ada_records["records"][0]["revision"], json!(1));
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn only_the_current_key_stores_anything(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db).await;
    let device = Device::sign_up(&app, "ada").await;
    let stranger = Keys::generate(&mut OsRandom);
    let id = Uuid::new_v4();
    let early = device.write(&[write(id, 0, &stranger, &[])]).await;
    assert_eq!(early.status, StatusCode::CONFLICT);
    assert_eq!(early.body["code"], "ENCRYPTION_OFF");

    let keys = device.encrypt().await;
    let other = device.write(&[write(id, 0, &stranger, &[])]).await;
    assert_eq!(other.body["code"], "ENCRYPTION_KEY_REPLACED");
    let readable = json!({ "id": id, "revision": 0, "body": { "name": "Ada" } });
    assert_eq!(
        device.write(&[readable]).await.status,
        StatusCode::BAD_REQUEST
    );
    let kid = keys.kid().to_string();
    let posing =
        json!({ "id": id, "revision": 0, "body": { "kid": kid, "sealed": "{\"name\":\"Ada\"}" } });
    assert_eq!(
        device.write(&[posing]).await.status,
        StatusCode::BAD_REQUEST
    );
    let file = device.upload(id, &keys, b"\xff\xd8 photo".to_vec()).await;
    assert_eq!(file.status, StatusCode::BAD_REQUEST);
    assert_eq!(list(&device, None).await["records"], json!([]));
}
