use rolodex_core::RecordService;
use rolodex_database::DbPool;

/// Shared state handed to every handler via `State<AppState>`.
#[derive(Clone)]
pub struct AppState {
    pub db: DbPool,
    pub records: RecordService,
}
