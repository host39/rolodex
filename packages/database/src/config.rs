//! Maps [`DbConfig`] into `sqlx` connection and pool options.

use std::time::Duration;

use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

use crate::env::EnvError;
use crate::types::DbConfig;

const IDLE_TIMEOUT: Duration = Duration::from_secs(60);

/// The driver's error is dropped: it can quote the URL, which carries the password.
pub fn connect_options(config: &DbConfig) -> Result<PgConnectOptions, EnvError> {
    config.url.parse().map_err(|_| EnvError {
        key: "database.env.invalid",
        fields: vec!["DATABASE_URL"],
    })
}

/// Pool sizing from the config. Callers may override, for example `max_connections(1)` for
/// one-shot migrate runs.
pub fn pool_options(config: &DbConfig) -> PgPoolOptions {
    PgPoolOptions::new()
        .max_connections(config.pool_max)
        .acquire_timeout(config.connection_timeout)
        .idle_timeout(IDLE_TIMEOUT)
}
