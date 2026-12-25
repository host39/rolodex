//! Encrypted records of the signed-in account, behind the guard of RSAuth.

use axum::extract::{DefaultBodyLimit, State};
use axum::routing::get;
use axum::{Json, Router};
use rolodex_contracts::{
    AcceptedWrite, MAX_BODY, OutdatedFile, OutdatedQuery, OutdatedResponse, RecordState,
    RecordsQuery, RecordsResponse, Sealed, WriteRequest, WriteResponse,
};
use rolodex_core::{Cursor, DomainError, Record, Write};
use rolodex_middleware::{Caller, HttpError, JsonBody, QueryParams, Session};

use crate::config::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/v1/records", get(list).post(write))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .route("/v1/outdated", get(list_outdated))
}

/// Changes after the cursor. The contacts in them stay encrypted.
async fn list(
    State(state): State<AppState>,
    caller: Caller,
    QueryParams(query): QueryParams<RecordsQuery>,
) -> Result<Json<RecordsResponse>, HttpError> {
    let cursor = query
        .cursor
        .map(|cursor| cursor.parse::<Cursor>())
        .transpose()
        .map_err(|()| DomainError::validation("The cursor is malformed.").with_field("cursor"))?;
    let kid = state.encryption.find_kid(caller.user_id).await?;
    let page = state
        .records
        .list(caller.user_id, cursor, kid.as_deref())
        .await?;
    Ok(Json(RecordsResponse {
        cursor: page.cursor.to_string(),
        records: page.records.into_iter().map(to_state).collect(),
        more: page.more,
        outdated: page.outdated,
    }))
}

/// Stores all of the writes or none. Refuses what the current key of the account did not encrypt.
async fn write(
    State(state): State<AppState>,
    caller: Caller,
    session: Session,
    JsonBody(request): JsonBody<WriteRequest>,
) -> Result<Json<WriteResponse>, HttpError> {
    session.check(&state.auth).await?;
    let kids = request
        .writes
        .iter()
        .filter_map(|write| write.body.as_ref())
        .map(|body| body.kid.as_str());
    state.encryption.admit(caller.user_id, kids).await?;
    let writes: Vec<Write> = request
        .writes
        .into_iter()
        .map(|write| Write {
            id: write.id,
            revision: write.revision,
            body: write.body.map(|body| rolodex_core::Sealed {
                kid: body.kid,
                text: body.sealed,
            }),
            files: write.files,
        })
        .collect();
    let accepted = state.records.write(caller.user_id, &writes).await?;
    tracing::info!(user_id = %caller.user_id, count = accepted.len(), "api.records.written");
    Ok(Json(WriteResponse {
        accepted: accepted
            .into_iter()
            .map(|accepted| AcceptedWrite {
                id: accepted.id,
                revision: accepted.revision,
            })
            .collect(),
    }))
}

/// Some of what an earlier key encrypted. A device sends it back encrypted with the current one.
async fn list_outdated(
    State(state): State<AppState>,
    caller: Caller,
    QueryParams(query): QueryParams<OutdatedQuery>,
) -> Result<Json<OutdatedResponse>, HttpError> {
    let Some(kid) = state.encryption.find_kid(caller.user_id).await? else {
        return Ok(Json(OutdatedResponse::default()));
    };
    let outdated = state
        .records
        .list_outdated(caller.user_id, &kid, query.after)
        .await?;
    Ok(Json(OutdatedResponse {
        records: outdated.records.into_iter().map(to_state).collect(),
        files: outdated
            .files
            .into_iter()
            .map(|id| OutdatedFile { id })
            .collect(),
    }))
}

fn to_state(record: Record) -> RecordState {
    RecordState {
        id: record.id,
        revision: record.revision,
        body: record.body.map(|body| Sealed {
            kid: body.kid,
            sealed: body.text,
        }),
    }
}

#[cfg(test)]
mod tests;
