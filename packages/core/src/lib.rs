//! Domain layer: entities, services, repository ports, and shared errors.
//!
//! The vault keeps opaque records: the domain knows their ids, revisions, and ciphertext length,
//! never their contents. See `docs/adr/001-domain-driven-design.md`.
//!
//! This crate must not depend on HTTP, database, or logging implementations.

pub mod domains;
pub mod ports;
pub mod shared;

pub use crate::domains::records::{
    ExpectedRevision, MIN_CIPHERTEXT, Record, RecordRepository, RecordService, RecordVersion,
};
// Ports (interfaces implemented by adapters in other crates)
pub use crate::ports::logger::LogLevel;
// Shared errors and types
pub use crate::shared::errors::{BoxError, Context, DomainError, DomainResult};
pub use crate::shared::types::Environment;
