//! Health routes: liveness and readiness. The client and the container probe read the status
//! only, so neither sends a body.

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use rolodex_middleware::method_not_allowed;

use crate::config::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
        .method_not_allowed_fallback(method_not_allowed)
}

pub async fn health() -> StatusCode {
    StatusCode::OK
}

/// `200` when the database answers and has the columns the API needs.
pub async fn ready(State(state): State<AppState>) -> StatusCode {
    if rolodex_database::ready(&state.db).await {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use rolodex_database::{DbConfig, Env};

    use crate::helpers::testing::{MemoryRecords, app, app_with, get, send};

    #[tokio::test]
    async fn health_answers_without_a_token_or_a_body() {
        let response = get(app(), "/health").await;
        assert_eq!(response.status, StatusCode::OK);
        assert!(response.body.is_empty());
    }

    #[tokio::test]
    async fn other_methods_answer_the_shared_error_body() {
        let request = Request::builder()
            .method("POST")
            .uri("/health")
            .body(Body::empty())
            .expect("request");
        let response = send(app(), request).await;
        assert_eq!(response.status, StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(response.headers[header::ALLOW], "GET,HEAD");
        assert_eq!(response.json()["code"], "METHOD_NOT_ALLOWED");
        assert!(response.json()["requestId"].is_string());
    }

    #[tokio::test]
    async fn ready_returns_503_when_the_database_is_unreachable() {
        let response = get(app(), "/ready").await;
        assert_eq!(response.status, StatusCode::SERVICE_UNAVAILABLE);
        assert!(response.body.is_empty());
    }

    #[tokio::test]
    #[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
    async fn ready_returns_200_when_the_database_is_reachable() {
        let config = DbConfig::parse(&Env::load()).expect("DATABASE_URL is set");
        let app = app_with(&config, Arc::new(MemoryRecords::default()));
        let response = get(app, "/ready").await;
        assert_eq!(response.status, StatusCode::OK);
    }
}
