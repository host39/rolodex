//! Persistence: Postgres client, environment parsing, migrations, and the `sqlx` implementation
//! of the repository trait defined in `rolodex-core`.

pub mod client;
pub mod config;
pub mod env;
pub mod operations;
pub mod repositories;
pub mod types;

pub use crate::client::{create_pool, ping};
pub use crate::env::{Env, EnvError, EnvParser};
pub use crate::repositories::SqlxRecordRepository;
pub use crate::types::{DbConfig, DbPool, DbSsl};
