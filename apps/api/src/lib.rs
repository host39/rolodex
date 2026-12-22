//! HTTP adapter: builds the axum app from its dependencies.
//!
//! The server gets its dependencies from [`helpers::bootstrap::ApiContext::create`].
//! Route handlers never wire services themselves. The vault serves no OpenAPI document or UI, so
//! health checks stay its only unauthenticated surface; `README.md` documents the API.

pub mod config;
pub mod helpers;
pub mod routes;

use std::sync::Arc;

use axum::Router;
use axum::middleware::from_fn;
use rolodex_core::{RecordRepository, RecordService};
use rolodex_database::DbPool;
use rolodex_middleware::{
    Bearer, RECORD_REQUESTS, catch_panics, deadline, not_found, request_id, request_logger,
    security_headers,
};

pub use crate::config::{AppConfig, AppState};

pub struct AppDependencies {
    pub token: String,
    pub db: DbPool,
    pub records: Arc<dyn RecordRepository>,
}

pub fn create_app(dependencies: AppDependencies) -> Router {
    let AppDependencies { token, db, records } = dependencies;
    let state = AppState {
        db,
        records: RecordService::new(records),
    };

    // `layer` wraps everything added before it, so the last layer is the outermost.
    routes::router(Bearer::new(&token, RECORD_REQUESTS))
        .fallback(not_found)
        .layer(from_fn(deadline))
        .layer(catch_panics())
        .layer(from_fn(request_logger))
        .layer(from_fn(request_id))
        .layer(from_fn(security_headers))
        .with_state(state)
}
