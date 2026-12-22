//! Database operations for API startup and the one-shot migration command.

pub mod migrate;

use rolodex_core::{BoxError, Environment, LogLevel};
use rolodex_logger::LoggerOptions;

use crate::env::{Env, EnvParser};

/// Parses `ENVIRONMENT` and `LOG_LEVEL` and installs the logger. Both are optional: an unset
/// environment is `production`, and the vault logs warnings and errors only.
pub fn start(env: &Env) -> Result<Environment, BoxError> {
    let mut parser = EnvParser::new(env);
    let environment = parser.parse_or("ENVIRONMENT", Environment::Production);
    let level = parser.parse_or("LOG_LEVEL", LogLevel::Warn);
    parser.finish("database.env.invalid")?;
    rolodex_logger::init(LoggerOptions { environment, level })?;
    Ok(environment)
}
