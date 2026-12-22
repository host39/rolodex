//! The composition root: prepares the schema, then builds sign-in, the services and the app.

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use rolodex_core::{BoxError, RecordRepository};
use rolodex_database::operations::migrate;
use rolodex_database::{DbPool, Env, SqlxRecordRepository};
use rolodex_logger::LoggerOptions;
use rsauth::{AuthConfig, RsAuth};

use crate::config::AppConfig;
use crate::{AppDependencies, create_app};

/// How often what nobody needs anymore is deleted.
const PURGE_INTERVAL: Duration = Duration::from_secs(60 * 60);

/// The settings of RSAuth. The key vault is always on, because every account is encrypted.
fn parse_auth(env: &Env) -> Result<AuthConfig, BoxError> {
    let mut variables = env.vars().clone();
    variables.insert("AUTH_VAULT".to_owned(), "true".to_owned());
    Ok(AuthConfig::parse(&variables)?)
}

pub struct ApiContext {
    pub config: AppConfig,
    pub app: Router,
    pub db: DbPool,
    pub auth: RsAuth,
    pub records: Arc<dyn RecordRepository>,
}

impl ApiContext {
    /// Builds the context from the process environment. Must run inside a Tokio runtime.
    pub async fn create() -> Result<Self, BoxError> {
        // An error only means that a provider is installed already.
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let env = Env::load();
        let config = AppConfig::parse(&env)?;
        rolodex_logger::init(LoggerOptions {
            environment: config.environment,
            level: config.log_level,
        })?;

        let db = rolodex_database::create_pool(&config.db);
        migrate::prepare(&db, config.auto_migrate).await?;
        let auth = RsAuth::builder()
            .pool(db.clone())
            .config(parse_auth(&env)?)
            .build()
            .await?;
        let records: Arc<dyn RecordRepository> = Arc::new(SqlxRecordRepository::new(db.clone()));
        let app = create_app(AppDependencies {
            config: config.clone(),
            db: db.clone(),
            auth: auth.clone(),
            records: Arc::clone(&records),
        })?;
        Ok(Self {
            config,
            app,
            db,
            auth,
            records,
        })
    }

    /// Deletes expired sessions, old failed sign-ins and files that never became part of a contact
    /// for as long as the server runs.
    pub fn purge_hourly(&self) {
        let service = self.auth.service().clone();
        let records = Arc::clone(&self.records);
        tokio::spawn(async move {
            let mut hourly = tokio::time::interval(PURGE_INTERVAL);
            loop {
                hourly.tick().await;
                if let Err(error) = service.purge().await {
                    tracing::warn!(error = %error, "api.auth.purge-failed");
                }
                if let Err(error) = records.purge_files().await {
                    tracing::warn!(error = %error, "api.files.purge-failed");
                }
            }
        });
    }
}
