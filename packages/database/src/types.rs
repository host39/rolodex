use std::fmt;
use std::time::Duration;

use sqlx::PgPool;

/// Connection pool shared by repositories.
pub type DbPool = PgPool;

/// `Debug` hides the URL, which carries the password, so a logged config never does.
#[derive(Clone, Eq, PartialEq)]
pub struct DbConfig {
    pub url: String,
    pub pool_max: u32,
    pub connection_timeout: Duration,
}

/// What `Debug` prints in place of a secret.
const REDACTED: &str = "[redacted]";

impl fmt::Debug for DbConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DbConfig")
            .field("url", &REDACTED)
            .field("pool_max", &self.pool_max)
            .field("connection_timeout", &self.connection_timeout)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_hides_passwords() {
        let config = DbConfig {
            url: "postgres://postgres:db-secret@localhost/rolodex".to_owned(),
            pool_max: 1,
            connection_timeout: Duration::from_secs(1),
        };
        let printed = format!("{config:?}");
        assert!(!printed.contains("secret"), "{printed}");
    }
}
