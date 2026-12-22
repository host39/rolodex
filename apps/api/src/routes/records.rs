//! The vault API. Bodies are opaque envelopes; `ETag` and `If-Match` carry quoted decimal
//! revisions.

use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::from_fn_with_state;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use rolodex_core::{DomainError, ExpectedRevision, RecordVersion};
use rolodex_middleware::{
    Bearer, HttpError, PathParams, QueryParams, RawBody, auth, method_not_allowed,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::config::AppState;

/// Largest envelope a `PUT` accepts.
const BODY_LIMIT: usize = 16 * 1024 * 1024;

#[derive(Deserialize)]
struct Cursor {
    after: Option<Uuid>,
}

#[derive(Serialize)]
struct Page {
    records: Vec<PageEntry>,
}

/// The revision lets the client fetch only the records that changed since its last read.
#[derive(Serialize)]
struct PageEntry {
    id: Uuid,
    revision: i64,
}

impl From<RecordVersion> for PageEntry {
    fn from(RecordVersion { id, revision }: RecordVersion) -> Self {
        Self { id, revision }
    }
}

pub fn router(bearer: Bearer) -> Router<AppState> {
    Router::new()
        .route("/v1/records", get(list))
        .route("/v1/records/{id}", get(read).put(write).delete(remove))
        // Before the guard, so a wrong method without the token still answers 401.
        .method_not_allowed_fallback(method_not_allowed)
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .route_layer(from_fn_with_state(bearer, auth))
}

async fn list(
    State(state): State<AppState>,
    QueryParams(cursor): QueryParams<Cursor>,
) -> Result<Json<Page>, HttpError> {
    let versions = state.records.list(cursor.after).await.map_err(failure)?;
    let records = versions.into_iter().map(PageEntry::from).collect();
    Ok(Json(Page { records }))
}

async fn read(
    State(state): State<AppState>,
    PathParams(id): PathParams<Uuid>,
) -> Result<Response, HttpError> {
    // Not `DomainError::not_found`: its message would put the record id in the logs.
    let record = state
        .records
        .get(id)
        .await
        .map_err(failure)?
        .ok_or_else(|| HttpError::status(StatusCode::NOT_FOUND, "Record not found", "NOT_FOUND"))?;
    Ok(([(header::ETAG, tag(record.revision))], record.ciphertext).into_response())
}

async fn write(
    State(state): State<AppState>,
    PathParams(id): PathParams<Uuid>,
    headers: HeaderMap,
    RawBody(bytes): RawBody,
) -> Result<Response, HttpError> {
    let expected = expected_revision(&headers)?;
    let saved = state
        .records
        .write(id, expected, &bytes)
        .await
        .map_err(failure)?
        .ok_or_else(stale)?;
    Ok((StatusCode::NO_CONTENT, [(header::ETAG, tag(saved))]).into_response())
}

async fn remove(
    State(state): State<AppState>,
    PathParams(id): PathParams<Uuid>,
    headers: HeaderMap,
) -> Result<StatusCode, HttpError> {
    let expected = expected_revision(&headers)?;
    if state.records.delete(id, expected).await.map_err(failure)? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(stale())
    }
}

fn tag(revision: i64) -> String {
    format!("\"{revision}\"")
}

/// The one `If-Match` header: `428` when missing, `400` when it is not a quoted revision.
fn expected_revision(headers: &HeaderMap) -> Result<ExpectedRevision, HttpError> {
    let mut values = headers.get_all(header::IF_MATCH).iter();
    let value = values.next().ok_or_else(|| {
        HttpError::status(
            StatusCode::PRECONDITION_REQUIRED,
            "Send the expected revision in If-Match.",
            "PRECONDITION_REQUIRED",
        )
    })?;
    value
        .to_str()
        .ok()
        .and_then(|tag| tag.strip_prefix('"')?.strip_suffix('"'))
        .and_then(ExpectedRevision::parse)
        .filter(|_| values.next().is_none())
        .ok_or_else(|| DomainError::validation("If-Match must be one quoted revision.").into())
}

fn stale() -> HttpError {
    HttpError::status(
        StatusCode::PRECONDITION_FAILED,
        "The revision is stale.",
        "PRECONDITION_FAILED",
    )
}

/// Storage failures answer `503`, which clients retry. Only the dotted key is logged: the
/// driver's error could quote a record.
fn failure(error: DomainError) -> HttpError {
    let DomainError::Internal { key, .. } = error else {
        return error.into();
    };
    tracing::error!(key, "api.database.request-failed");
    HttpError::status(
        StatusCode::SERVICE_UNAVAILABLE,
        "The vault is unavailable.",
        "SERVICE_UNAVAILABLE",
    )
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::Router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use uuid::Uuid;

    use crate::helpers::testing::{
        FailingRecords, MemoryRecords, TOKEN, TestResponse, app, app_over, send,
    };
    use crate::routes::records::BODY_LIMIT;

    const ENVELOPE: [u8; 28] = [7; 28];

    async fn call(
        app: &Router,
        method: &str,
        uri: &str,
        revisions: &[&str],
        body: impl Into<Body>,
    ) -> TestResponse {
        let mut request = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"));
        for revision in revisions {
            request = request.header(header::IF_MATCH, *revision);
        }
        send(app.clone(), request.body(body.into()).expect("request")).await
    }

    fn record() -> String {
        format!("/v1/records/{}", Uuid::nil())
    }

    fn assert_error(response: &TestResponse, status: StatusCode, code: &str) {
        assert_eq!(response.status, status);
        assert_eq!(response.json()["code"], code);
        assert_eq!(response.headers[header::CACHE_CONTROL], "no-store");
    }

    #[tokio::test]
    async fn every_record_route_needs_the_token() {
        for (method, uri) in [
            ("GET", "/v1/records".to_owned()),
            ("GET", record()),
            ("PUT", record()),
            ("DELETE", record()),
        ] {
            let request = Request::builder()
                .method(method)
                .uri(uri)
                .body(Body::empty())
                .expect("request");
            let response = send(app(), request).await;
            assert_error(&response, StatusCode::UNAUTHORIZED, "UNAUTHORIZED");
            assert_eq!(response.headers[header::WWW_AUTHENTICATE], "Bearer");
        }
    }

    #[tokio::test]
    async fn a_record_lives_through_its_revisions() {
        let app = app_over(Arc::new(MemoryRecords::default()));
        let missing = call(&app, "GET", &record(), &[], Body::empty()).await;
        assert_error(&missing, StatusCode::NOT_FOUND, "NOT_FOUND");

        let created = call(&app, "PUT", &record(), &["\"0\""], ENVELOPE.to_vec()).await;
        assert_eq!(created.status, StatusCode::NO_CONTENT);
        assert_eq!(created.headers[header::ETAG], "\"1\"");

        let again = call(&app, "PUT", &record(), &["\"0\""], ENVELOPE.to_vec()).await;
        assert_error(
            &again,
            StatusCode::PRECONDITION_FAILED,
            "PRECONDITION_FAILED",
        );

        let read = call(&app, "GET", &record(), &[], Body::empty()).await;
        assert_eq!(read.status, StatusCode::OK);
        assert_eq!(read.headers[header::ETAG], "\"1\"");
        assert_eq!(
            read.headers[header::CONTENT_TYPE],
            "application/octet-stream"
        );
        assert_eq!(read.body, ENVELOPE.as_slice());

        let page = call(&app, "GET", "/v1/records", &[], Body::empty()).await;
        assert_eq!(
            page.json(),
            serde_json::json!({ "records": [{ "id": Uuid::nil(), "revision": 1 }] })
        );

        let stale = call(&app, "DELETE", &record(), &["\"2\""], Body::empty()).await;
        assert_eq!(stale.status, StatusCode::PRECONDITION_FAILED);
        let removed = call(&app, "DELETE", &record(), &["\"1\""], Body::empty()).await;
        assert_eq!(removed.status, StatusCode::NO_CONTENT);
    }

    #[tokio::test]
    async fn refuses_missing_and_malformed_preconditions() {
        for method in ["PUT", "DELETE"] {
            let response = call(&app(), method, &record(), &[], ENVELOPE.to_vec()).await;
            assert_error(
                &response,
                StatusCode::PRECONDITION_REQUIRED,
                "PRECONDITION_REQUIRED",
            );
            for revisions in [
                &["*"] as &[&str],
                &["0"],
                &["\"01\""],
                &["\"-1\""],
                &["\"1\"", "\"1\""],
            ] {
                let response = call(&app(), method, &record(), revisions, ENVELOPE.to_vec()).await;
                assert_error(&response, StatusCode::BAD_REQUEST, "VALIDATION_ERROR");
            }
        }
    }

    #[tokio::test]
    async fn refuses_bad_ids_and_sizes() {
        for uri in ["/v1/records?after=bad", "/v1/records/bad"] {
            let response = call(&app(), "GET", uri, &[], Body::empty()).await;
            assert_error(&response, StatusCode::BAD_REQUEST, "VALIDATION_ERROR");
        }
        let short = call(&app(), "PUT", &record(), &["\"0\""], vec![0; 27]).await;
        assert_error(&short, StatusCode::BAD_REQUEST, "VALIDATION_ERROR");

        let app = app_over(Arc::new(MemoryRecords::default()));
        let largest = call(&app, "PUT", &record(), &["\"0\""], vec![0; BODY_LIMIT]).await;
        assert_eq!(largest.status, StatusCode::NO_CONTENT);
        let larger = call(&app, "PUT", &record(), &["\"1\""], vec![0; BODY_LIMIT + 1]).await;
        assert_error(&larger, StatusCode::PAYLOAD_TOO_LARGE, "PAYLOAD_TOO_LARGE");
    }

    #[tokio::test]
    async fn storage_failures_answer_503_without_details() {
        let app = app_over(Arc::new(FailingRecords));
        for (method, uri) in [
            ("GET", "/v1/records".to_owned()),
            ("GET", record()),
            ("PUT", record()),
            ("DELETE", record()),
        ] {
            let response = call(&app, method, &uri, &["\"1\""], ENVELOPE.to_vec()).await;
            assert_error(
                &response,
                StatusCode::SERVICE_UNAVAILABLE,
                "SERVICE_UNAVAILABLE",
            );
            assert!(!response.json().to_string().contains("secret"));
        }
    }

    #[tokio::test]
    async fn unknown_routes_and_methods_keep_their_status() {
        let missing = call(&app(), "GET", "/missing", &[], Body::empty()).await;
        assert_error(&missing, StatusCode::NOT_FOUND, "NOT_FOUND");
        let request = Request::builder()
            .method("POST")
            .uri("/v1/records")
            .body(Body::empty())
            .expect("request");
        let response = send(app(), request).await;
        assert_error(&response, StatusCode::UNAUTHORIZED, "UNAUTHORIZED");
        let allowed = call(&app(), "POST", "/v1/records", &[], Body::empty()).await;
        assert_error(
            &allowed,
            StatusCode::METHOD_NOT_ALLOWED,
            "METHOD_NOT_ALLOWED",
        );
        assert_eq!(allowed.headers[header::ALLOW], "GET,HEAD");
    }
}
