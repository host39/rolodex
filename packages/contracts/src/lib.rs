//! What the clients and the server say to each other (`docs/sync.md`). Names are camelCase in JSON.
//! Contacts and files cross only encrypted, so nothing here says what they contain.

mod envelopes;
mod error;
mod records;

pub use crate::envelopes::DetailsResponse;
pub use crate::error::ErrorResponse;
pub use crate::records::{
    AcceptedWrite, KEY_HEADER, MAX_BODY, MAX_FILE, MAX_FILES, MAX_SEALED, MAX_WRITES, OutdatedFile,
    OutdatedQuery, OutdatedResponse, RecordState, RecordWrite, RecordsQuery, RecordsResponse,
    Sealed, WriteRequest, WriteResponse,
};
