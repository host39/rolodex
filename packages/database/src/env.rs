//! Environment parsing for the database (`DATABASE_URL`) and shared helpers other crates reuse.
//!
//! Parsing takes an [`Env`] map rather than reading the process environment directly so tests
//! can pass fixed values. Every invalid or missing variable is collected before failing, and the
//! error message is a dotted key followed by the variable names.

use std::collections::HashMap;
use std::str::FromStr;
use std::time::Duration;

use crate::types::DbConfig;

pub const DB_POOL_MAX: u32 = 8;
pub const DB_CONNECTION_TIMEOUT: Duration = Duration::from_secs(5);

/// A snapshot of environment variables. Blank values count as unset.
#[derive(Clone, Debug, Default)]
pub struct Env(HashMap<String, String>);

impl Env {
    /// Reads the process environment.
    pub fn load() -> Self {
        std::env::vars().collect()
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.0
            .get(name)
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
    }
}

impl FromIterator<(String, String)> for Env {
    fn from_iter<I: IntoIterator<Item = (String, String)>>(iter: I) -> Self {
        Self(iter.into_iter().collect())
    }
}

impl<const N: usize> From<[(&str, &str); N]> for Env {
    fn from(pairs: [(&str, &str); N]) -> Self {
        pairs
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect()
    }
}

#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("{key} {}", fields.join(", "))]
pub struct EnvError {
    pub key: &'static str,
    pub fields: Vec<&'static str>,
}

/// Collects values and the names of variables that are missing or invalid.
#[derive(Debug)]
pub struct EnvParser<'a> {
    env: &'a Env,
    invalid: Vec<&'static str>,
}

impl<'a> EnvParser<'a> {
    pub fn new(env: &'a Env) -> Self {
        Self {
            env,
            invalid: Vec::new(),
        }
    }

    /// A required string. Records the variable as invalid when unset.
    pub fn required(&mut self, name: &'static str) -> String {
        match self.env.get(name) {
            Some(value) => value.to_owned(),
            None => {
                self.reject(name);
                String::new()
            }
        }
    }

    pub fn optional(&self, name: &'static str) -> Option<String> {
        self.env.get(name).map(str::to_owned)
    }

    /// An optional value parsed with `FromStr`, falling back to `default` when unset.
    pub fn parse_or<T: FromStr>(&mut self, name: &'static str, default: T) -> T {
        match self.env.get(name).map(str::parse) {
            None => default,
            Some(Ok(value)) => value,
            Some(Err(_)) => {
                self.reject(name);
                default
            }
        }
    }

    /// Records a variable as invalid for a rule checked by the caller.
    pub fn reject(&mut self, name: &'static str) {
        if !self.invalid.contains(&name) {
            self.invalid.push(name);
        }
    }

    /// Fails with `key` and every invalid variable name, if any.
    pub fn finish(self, key: &'static str) -> Result<(), EnvError> {
        if self.invalid.is_empty() {
            Ok(())
        } else {
            Err(EnvError {
                key,
                fields: self.invalid,
            })
        }
    }
}

impl DbConfig {
    /// Parses `DATABASE_URL`.
    pub fn parse(env: &Env) -> Result<Self, EnvError> {
        let mut parser = EnvParser::new(env);
        let url = parser.required("DATABASE_URL");
        parser.finish("database.env.invalid")?;

        Ok(Self {
            url,
            pool_max: DB_POOL_MAX,
            connection_timeout: DB_CONNECTION_TIMEOUT,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_database_url() {
        let env = Env::from([("DATABASE_URL", "postgres://localhost/rolodex")]);
        let config = DbConfig::parse(&env).expect("valid");
        assert_eq!(config.url, "postgres://localhost/rolodex");
        assert_eq!(config.pool_max, DB_POOL_MAX);
    }

    #[test]
    fn requires_the_database_url() {
        let error = DbConfig::parse(&Env::from([("DATABASE_URL", " ")])).expect_err("invalid");
        assert_eq!(error.to_string(), "database.env.invalid DATABASE_URL");
    }
}
