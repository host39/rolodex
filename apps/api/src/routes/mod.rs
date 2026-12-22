//! Route modules. Each exposes `router()`; mount it here.

pub mod health;
pub mod records;

use axum::Router;
use rolodex_middleware::Bearer;

use crate::config::AppState;

/// Every route. Only the record routes need the bearer token.
pub fn router(bearer: Bearer) -> Router<AppState> {
    records::router(bearer).merge(health::router())
}
