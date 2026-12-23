//! The rules for contacts, the same on every device. The crate does no IO: the clients hand it
//! opened contacts, the date and new ids, and it answers with what to show or what to write.

mod assistant;
mod book;
mod caller;
mod contact;
mod dates;
mod error;
mod filters;
mod fixes;
mod interchange;
mod proposal;
mod relations;
mod review;
mod text;
mod transfer;
mod view;

pub use crate::assistant::{Question, Shared, answer};
pub use crate::book::{Book, Changes, ContactEntry, Entry, Item, Times, Write};
pub use crate::caller::{CallerName, caller_name};
pub use crate::contact::{Contact, Link, MAX_FILE, MAX_FILES, PHOTO_TYPES, StoredFile};
pub use crate::dates::{Birthday, MAX_WINDOW, Occurrence, birthdays, upcoming_dates};
pub use crate::error::{ContactError, Outcome};
pub use crate::filters::{Facet, Facets, Filters, LastEdited, facets};
pub use crate::fixes::{Fix, fixes};
pub use crate::proposal::{MAX_PROPOSAL, Proposal, read_proposal};
pub use crate::relations::{Connection, PAIRS, connect};
pub use crate::review::{Duplicate, MergePlan, duplicates, merge, plan_merge};
pub use crate::transfer::{
    Import, ImportedFile, MAX_CONTACTS, MAX_IMPORT, Preview, Selection, export_contact,
    parse_import, select,
};
pub use crate::view::View;
