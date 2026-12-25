use std::sync::Arc;

use rolodex_core::RecordService;
use rolodex_database::DbPool;
use rsauth::RsAuth;

use crate::config::AppConfig;
use crate::helpers::encryption::Encryption;
use crate::helpers::uploads::UploadSlots;

/// Shared state handed to every handler via `State<AppState>`.
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub db: DbPool,
    pub auth: RsAuth,
    pub records: Arc<RecordService>,
    pub encryption: Encryption,
    pub(crate) uploads: Arc<UploadSlots>,
}
