//! Domain layer: entities, services, repository ports, and shared errors.
//!
//! Records and files arrive encrypted: the domain knows their ids, revisions, sizes and keys' ids,
//! never their contents. See `docs/adr/001-domain-driven-design.md`.
//!
//! This crate must not depend on HTTP, database, or logging implementations.

pub mod domains;
pub mod ports;
pub mod shared;

pub use crate::domains::records::{
    Accepted, Cursor, Limits, Outdated, Page, Record, RecordRepository, RecordService, Sealed,
    StoredFile, Write,
};
// Ports (interfaces implemented by adapters in other crates)
pub use crate::ports::logger::LogLevel;
// Shared errors and types
pub use crate::shared::errors::{BoxError, Context, DomainError, DomainResult};
pub use crate::shared::types::Environment;
