use serde::Serialize;

use crate::contact::{Contact, StoredFile};

/// All that the phone's own contacts get of a person, where every app with access can read it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct CallerName<'a> {
    pub name: &'a str,
    pub numbers: &'a [String],
    /// To be copied without what the camera wrote into it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photo: Option<&'a StoredFile>,
}

/// Nothing for a person who was not chosen or is archived.
pub fn caller_name(contact: &Contact) -> Option<CallerName<'_>> {
    (contact.phone_sync && !contact.archived).then(|| CallerName {
        name: &contact.name,
        numbers: &contact.numbers,
        photo: contact.photos.first(),
    })
}
