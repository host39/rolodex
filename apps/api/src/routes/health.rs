//! Health routes: liveness and readiness. The client and the container probe read the status
//! only, so neither sends a body.

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;

use crate::config::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
}

pub async fn health() -> StatusCode {
    StatusCode::OK
}

/// `200` when the database answers and has the columns the API needs.
pub async fn ready(State(state): State<AppState>) -> StatusCode {
    if rolodex_database::ping(&state.db).await {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, header};
    use rolodex_database::DbPool;
    use rolodex_database::operations::migrate;

    use super::*;
    use crate::helpers::testing::{app, app_on, get, send};

    #[tokio::test]
    async fn health_answers_without_a_session_or_a_body() {
        let response = get(app().await, "/health").await;
        assert_eq!(response.status, StatusCode::OK);
        assert!(response.text.is_empty());
    }

    #[tokio::test]
    async fn other_methods_answer_the_shared_error_body() {
        let request = Request::post("/health")
            .body(Body::empty())
            .expect("request");
        let response = send(app().await, request).await;
        assert_eq!(response.status, StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(response.headers[header::ALLOW], "GET,HEAD");
        assert_eq!(response.body["code"], "METHOD_NOT_ALLOWED");
        assert!(response.body["requestId"].is_string());
    }

    #[tokio::test]
    async fn ready_returns_503_when_the_database_is_unreachable() {
        let response = get(app().await, "/ready").await;
        assert_eq!(response.status, StatusCode::SERVICE_UNAVAILABLE);
    }

    #[sqlx::test(migrations = false)]
    #[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
    async fn ready_returns_200_when_the_database_is_reachable(db: DbPool) {
        migrate::prepare(&db, true).await.expect("migrated");
        let response = get(app_on(db).await, "/ready").await;
        assert_eq!(response.status, StatusCode::OK);
    }
}
