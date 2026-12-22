use std::fmt;
use std::str::FromStr;

use uuid::Uuid;

/// An encrypted record. Only devices of its account can open it.
#[derive(Clone, Eq, PartialEq)]
pub struct Sealed {
    /// Id of the key.
    pub kid: String,
    pub text: String,
}

/// Leaves the text out, so that no log ever repeats a record.
impl fmt::Debug for Sealed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Sealed")
            .field("kid", &self.kid)
            .field("length", &self.text.len())
            .finish()
    }
}

/// A record as the server holds it. `body` is `None` once it is deleted.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    pub id: Uuid,
    pub revision: i64,
    pub body: Option<Sealed>,
}

/// A change that a device asks for.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Write {
    pub id: Uuid,
    /// The revision that this replaces. Zero for a new record.
    pub revision: i64,
    pub body: Option<Sealed>,
    pub files: Vec<Uuid>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Accepted {
    pub id: Uuid,
    pub revision: i64,
}

/// How far a device has read the changes of its account.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Cursor {
    /// Names one history of the account. A restored database can start another one, in which the
    /// revisions of the old one mean nothing.
    pub history: Uuid,
    pub revision: i64,
}

impl fmt::Display for Cursor {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}", self.history.simple(), self.revision)
    }
}

impl FromStr for Cursor {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (history, revision) = text.split_once('.').ok_or(())?;
        Ok(Self {
            history: Uuid::try_parse(history).map_err(drop)?,
            revision: revision.parse().map_err(drop)?,
        })
    }
}

/// Changes after a cursor, the oldest first.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page {
    pub cursor: Cursor,
    pub records: Vec<Record>,
    pub more: bool,
    /// Whether anything is left that the current key did not encrypt.
    pub outdated: bool,
}

/// Some of what the current key did not encrypt.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Outdated {
    pub records: Vec<Record>,
    pub files: Vec<Uuid>,
}

/// An encrypted file.
#[derive(Clone, Eq, PartialEq)]
pub struct StoredFile {
    pub kid: String,
    pub content: Vec<u8>,
}
