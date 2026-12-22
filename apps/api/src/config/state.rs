use std::sync::Arc;

use rolodex_core::RecordService;
use rolodex_database::DbPool;
use tokio::sync::Semaphore;

use crate::config::AppConfig;
use crate::helpers::encryption::Encryption;

/// Shared state handed to every handler via `State<AppState>`.
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub db: DbPool,
    pub records: Arc<RecordService>,
    pub encryption: Encryption,
    /// One permit for each file that may come in at the same time.
    pub uploads: Arc<Semaphore>,
}
