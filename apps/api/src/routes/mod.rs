//! Route modules. Each exposes `router()`; mount it here. `docs/sync.md` describes the records.

pub mod files;
pub mod health;
pub mod records;
pub mod web;

use axum::Router;
use rsauth::RsAuth;

use crate::config::AppState;

/// The health checks are public. RSAuth brings its own routes under `/api/auth` and `/api/admin`
/// and guards everything under `/api/v1`.
pub fn router(auth: &RsAuth) -> Router<AppState> {
    let guarded = records::router().merge(files::router()).layer(auth.guard());
    let (accounts, _) = auth.router().split_for_parts();
    Router::new()
        .merge(health::router())
        .nest("/api", accounts.merge(guarded))
}

#[cfg(test)]
mod device_tests;
