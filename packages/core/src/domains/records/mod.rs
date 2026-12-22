//! Encrypted records and the revision rule that guards every change.

pub mod entities;
pub mod repositories;
pub mod services;

pub use crate::domains::records::entities::{
    ExpectedRevision, MIN_CIPHERTEXT, Record, RecordVersion,
};
pub use crate::domains::records::repositories::RecordRepository;
pub use crate::domains::records::services::RecordService;
