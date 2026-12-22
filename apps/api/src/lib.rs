//! HTTP adapter: builds the axum app from its dependencies.
//!
//! The server gets its dependencies from [`helpers::bootstrap::ApiContext::create`].
//! Route handlers never wire services themselves.

pub mod config;
pub mod helpers;
pub mod routes;

use std::sync::Arc;

use axum::Router;
use axum::middleware::from_fn;
use rolodex_contracts::{MAX_FILES, MAX_SEALED, MAX_WRITES};
use rolodex_core::{BoxError, Limits, RecordRepository, RecordService};
use rolodex_database::DbPool;
use rolodex_middleware::{
    CorsOptions, catch_panics, cors, deadline, method_not_allowed, not_found, request_id,
    request_logger, security_headers,
};
use rsauth::RsAuth;
use tokio::sync::Semaphore;

pub use crate::config::{AppConfig, AppState};
use crate::helpers::encryption::Encryption;

/// Files that may come in at the same time.
const UPLOADS: usize = 8;

pub struct AppDependencies {
    pub config: AppConfig,
    pub db: DbPool,
    pub auth: RsAuth,
    pub records: Arc<dyn RecordRepository>,
}

/// Fails when RSAuth was built without its key vault.
pub fn create_app(dependencies: AppDependencies) -> Result<Router, BoxError> {
    let AppDependencies {
        config,
        db,
        auth,
        records,
    } = dependencies;

    let cors_options = CorsOptions {
        allow_localhost: config.environment.is_local(),
        allowed_origins: config.cors_allowed_origins.clone(),
    };
    let limits = Limits {
        writes: MAX_WRITES,
        files: MAX_FILES,
        record: MAX_SEALED,
        account: config.account_storage,
    };
    let state = AppState {
        config: Arc::new(config),
        db,
        encryption: Encryption::new(&auth)?,
        records: Arc::new(RecordService::new(records, limits)),
        uploads: Arc::new(Semaphore::new(UPLOADS)),
    };

    let router = routes::router(&auth).method_not_allowed_fallback(method_not_allowed);
    let router = match &state.config.web_dir {
        Some(dir) => router.fallback_service(routes::web::router(dir)),
        None => router.fallback(not_found),
    };

    // The last layer is the outermost.
    Ok(router
        .layer(from_fn(deadline))
        .layer(catch_panics())
        .layer(from_fn(request_logger))
        .layer(from_fn(request_id))
        .layer(from_fn(security_headers))
        .layer(cors(cors_options))
        .with_state(state))
}
