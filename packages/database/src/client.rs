use std::time::Duration;

use crate::config::{connect_options, pool_options};
use crate::env::EnvError;
use crate::types::{DbConfig, DbPool};

/// Readiness checks give up after this long so a down database cannot stall the probe.
const READY_TIMEOUT: Duration = Duration::from_secs(3);

/// Connections open on first use, including the server's startup schema check.
pub fn create_pool(config: &DbConfig) -> Result<DbPool, EnvError> {
    Ok(pool_options(config).connect_lazy_with(connect_options(config)?))
}

/// `true` when the database answers in time and has the columns the API needs.
pub async fn ready(pool: &DbPool) -> bool {
    let query = sqlx::query("SELECT revision, id, ciphertext FROM records LIMIT 0").execute(pool);
    matches!(tokio::time::timeout(READY_TIMEOUT, query).await, Ok(Ok(_)))
}
