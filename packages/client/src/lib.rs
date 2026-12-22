//! What a device does with a server: sign in, unlock, and exchange encrypted contacts and files
//! (`docs/sync.md`). Network, storage and pictures are behind [`Device`], so the same code runs in
//! a browser and in the installed apps. Everything that leaves this crate for the server or for the
//! storage of the device is encrypted, except for ids, revisions and sizes.

mod account;
mod contacts;
mod device;
mod error;
mod files;
mod keys;
mod people;
mod state;
mod sync;
mod transfer;
mod waiting;

pub use crate::account::{Session, SignUps, Welcome};
pub use crate::contacts::{ContactView, MergeReview, Overview, ProposalReview};
pub use crate::device::{Answer, Device, DeviceError, Meta, Method, Request};
pub use crate::error::ClientError;
pub use crate::files::FILE_LABEL;
pub use crate::keys::{Access, NewKey, Secret, Way, create_recovery_key};
pub use crate::people::{Person, SignedInDevice};
pub use crate::state::Client;
pub use crate::sync::RECORD_LABEL;
pub use crate::waiting::{Conflict, Unsent};
