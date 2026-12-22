use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Header with the id of the key that encrypted a file.
pub const KEY_HEADER: &str = "x-key-id";
/// Most writes of one request.
pub const MAX_WRITES: usize = 1000;
/// Most files of one record: 20 photos with a small copy each, and 20 other files.
pub const MAX_FILES: usize = 60;
/// Largest encrypted record, in characters.
pub const MAX_SEALED: usize = 4 * 1024 * 1024;
/// Largest encrypted file: 25 MiB and what the encryption adds.
pub const MAX_FILE: usize = 25 * 1024 * 1024 + 16 * 1024;
/// Largest JSON body.
pub const MAX_BODY: usize = 24 * 1024 * 1024;

/// An encrypted record. The names are those of RSAuth's envelope.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Sealed {
    /// Id of the key.
    pub kid: String,
    pub sealed: String,
}

/// `POST /api/v1/records`. All of the writes are stored, or none.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WriteRequest {
    pub writes: Vec<RecordWrite>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordWrite {
    pub id: Uuid,
    /// The revision that this replaces. Zero for a new record.
    pub revision: i64,
    /// Null deletes the record.
    pub body: Option<Sealed>,
    /// The stored files that belong to the record. Those that no record names anymore are deleted.
    #[serde(default)]
    pub files: Vec<Uuid>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WriteResponse {
    /// In the order of the request.
    pub accepted: Vec<AcceptedWrite>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptedWrite {
    pub id: Uuid,
    pub revision: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordsQuery {
    /// The cursor of the previous answer. Without one, the answer starts at the oldest record.
    pub cursor: Option<String>,
}

/// `GET /api/v1/records`: changes after the cursor, the oldest first.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordsResponse {
    pub cursor: String,
    pub records: Vec<RecordState>,
    /// Ask again with the new cursor for the rest.
    pub more: bool,
    /// `GET /api/v1/outdated` has something that a device should encrypt with the current key.
    pub outdated: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordState {
    pub id: Uuid,
    pub revision: i64,
    /// Null for a deleted record.
    pub body: Option<Sealed>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OutdatedQuery {
    /// The revision of the last record of the previous answer.
    #[serde(default)]
    pub after: i64,
}

/// `GET /api/v1/outdated`: some of what an earlier key encrypted. Both lists are empty at the end.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutdatedResponse {
    pub records: Vec<RecordState>,
    pub files: Vec<OutdatedFile>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutdatedFile {
    pub id: Uuid,
}
