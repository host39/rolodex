//! Encrypted records and files (`docs/sync.md`).

mod entities;
mod repository;
mod service;

pub use crate::domains::records::entities::{
    Accepted, Cursor, Outdated, Page, Record, Sealed, StoredFile, Write,
};
pub use crate::domains::records::repository::RecordRepository;
pub use crate::domains::records::service::{Limits, RecordService};
