//! The composition root prepares the schema before building the HTTP app.

use std::sync::Arc;

use axum::Router;
use rolodex_core::BoxError;
use rolodex_database::operations::migrate;
use rolodex_database::{DbPool, Env, SqlxRecordRepository};
use rolodex_logger::LoggerOptions;

use crate::config::AppConfig;
use crate::{AppDependencies, create_app};

pub struct ApiContext {
    pub config: AppConfig,
    pub app: Router,
    pub db: DbPool,
}

impl ApiContext {
    /// Builds the context from the process environment. Must run inside a Tokio runtime.
    pub async fn create() -> Result<Self, BoxError> {
        let config = AppConfig::parse(&Env::load())?;
        rolodex_logger::init(LoggerOptions {
            environment: config.environment,
            level: config.log_level,
        })?;

        let db = rolodex_database::create_pool(&config.db)?;
        migrate::prepare(&db, config.auto_migrate).await?;
        // A matching history does not prove the table is still there.
        if !rolodex_database::ready(&db).await {
            return Err("database.schema.unavailable".into());
        }
        let app = create_app(AppDependencies {
            token: config.token.clone(),
            db: db.clone(),
            records: Arc::new(SqlxRecordRepository::new(db.clone())),
        });

        Ok(Self { config, app, db })
    }
}
