//! Encrypted photos and files of the signed-in account, behind the guard of RSAuth.

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::State;
use axum::http::{HeaderMap, HeaderName, StatusCode, header};
use axum::routing::get;
use rolodex_contracts::{KEY_HEADER, MAX_FILE};
use rolodex_core::{DomainError, StoredFile};
use rolodex_middleware::{Caller, HttpError, PathParams, Session};
use uuid::Uuid;

use crate::config::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/v1/files/{id}", get(download).put(upload))
}

/// Stores a file before the record that names it. Without such a record it is deleted after a day.
async fn upload(
    State(state): State<AppState>,
    caller: Caller,
    session: Session,
    PathParams(id): PathParams<Uuid>,
    headers: HeaderMap,
    body: Body,
) -> Result<StatusCode, HttpError> {
    let kid = headers
        .get(KEY_HEADER)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| DomainError::validation("Name the key.").with_field(KEY_HEADER))?
        .to_owned();
    // Reserve capacity before buffering the body, and hold it while storing the file.
    let _slot = state.uploads.reserve(caller.user_id).ok_or_else(|| {
        HttpError::status(
            StatusCode::TOO_MANY_REQUESTS,
            "Uploads are busy. Try again after an active upload finishes.",
            "UPLOAD_BUSY",
        )
    })?;
    let content = to_bytes(body, MAX_FILE)
        .await
        .map_err(|_| {
            HttpError::status(
                StatusCode::PAYLOAD_TOO_LARGE,
                "The file is larger than 25 MiB, or its upload was cut off.",
                "PAYLOAD_TOO_LARGE",
            )
        })?
        .to_vec();
    session.check(&state.auth).await?;
    state
        .encryption
        .admit(caller.user_id, [kid.as_str()])
        .await?;
    let file = StoredFile { kid, content };
    state.records.save_file(caller.user_id, id, &file).await?;
    tracing::info!(user_id = %caller.user_id, bytes = file.content.len(), "api.files.stored");
    Ok(StatusCode::NO_CONTENT)
}

async fn download(
    State(state): State<AppState>,
    caller: Caller,
    PathParams(id): PathParams<Uuid>,
) -> Result<([(HeaderName, String); 2], Vec<u8>), HttpError> {
    let file = state.records.find_file(caller.user_id, id).await?;
    let headers = [
        (header::CONTENT_TYPE, "application/octet-stream".to_owned()),
        (HeaderName::from_static(KEY_HEADER), file.kid),
    ];
    Ok((headers, file.content))
}

#[cfg(test)]
mod tests;
