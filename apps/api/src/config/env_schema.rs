//! API configuration parsed from environment variables. See `docs/env.md`.

use std::fmt;

use rolodex_core::{Environment, LogLevel};
use rolodex_database::{DbConfig, Env, EnvError, EnvParser};

/// Shortest bearer token the server accepts.
const MIN_TOKEN: usize = 32;

/// `Debug` hides the token.
#[derive(Clone, Eq, PartialEq)]
pub struct AppConfig {
    pub environment: Environment,
    pub bind: String,
    pub log_level: LogLevel,
    pub auto_migrate: bool,
    pub token: String,
    pub db: DbConfig,
}

impl AppConfig {
    pub fn parse(env: &Env) -> Result<Self, EnvError> {
        let mut parser = EnvParser::new(env);
        let environment = parser.parse_or("ENVIRONMENT", Environment::Production);
        let bind = bind_address(env);
        let log_level = parser.parse_or("LOG_LEVEL", LogLevel::Warn);
        let auto_migrate = parser.parse_or("AUTO_MIGRATE", true);
        let token = parser.required("ROLODEX_TOKEN");
        if token.len() < MIN_TOKEN || !token.bytes().all(|byte| byte.is_ascii_graphic()) {
            parser.reject("ROLODEX_TOKEN");
        }
        parser.finish("api.config.env.invalid")?;

        Ok(Self {
            environment,
            bind,
            log_level,
            auto_migrate,
            token,
            db: DbConfig::parse(env)?,
        })
    }
}

/// `BIND`, also read on its own by `server probe`, which needs no other setting.
pub fn bind_address(env: &Env) -> String {
    env.get("BIND").unwrap_or("127.0.0.1:3000").to_owned()
}

impl fmt::Debug for AppConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AppConfig")
            .field("environment", &self.environment)
            .field("bind", &self.bind)
            .field("log_level", &self.log_level)
            .field("auto_migrate", &self.auto_migrate)
            .field("db", &self.db)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";

    fn env(extra: &[(&str, &str)]) -> Env {
        [
            ("DATABASE_URL", "postgres://postgres:db-secret@localhost/x"),
            ("ROLODEX_TOKEN", TOKEN),
        ]
        .iter()
        .chain(extra)
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect()
    }

    #[test]
    fn applies_defaults() {
        let config = AppConfig::parse(&env(&[])).expect("valid");
        assert_eq!(config.environment, Environment::Production);
        assert_eq!(config.bind, "127.0.0.1:3000");
        assert_eq!(config.log_level, LogLevel::Warn);
        assert!(config.auto_migrate);
    }

    #[test]
    fn hides_secrets_from_debug() {
        let printed = format!("{:?}", AppConfig::parse(&env(&[])).expect("valid"));
        assert!(!printed.contains(TOKEN), "{printed}");
        assert!(!printed.contains("db-secret"), "{printed}");
    }

    #[test]
    fn refuses_weak_tokens() {
        let spaced = "0123456789abcdef 123456789abcdef";
        for token in ["", "weak", spaced] {
            let error = AppConfig::parse(&env(&[("ROLODEX_TOKEN", token)])).expect_err("refused");
            assert_eq!(error.fields, vec!["ROLODEX_TOKEN"], "{token}");
        }
    }

    #[test]
    fn reports_invalid_values() {
        let error = AppConfig::parse(&env(&[("AUTO_MIGRATE", "never")])).expect_err("invalid");
        assert_eq!(error.fields, vec!["AUTO_MIGRATE"]);
    }
}
