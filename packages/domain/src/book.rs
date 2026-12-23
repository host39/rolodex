use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::contact::{Contact, Link};
use crate::dates::MAX_WINDOW;
use crate::error::{ContactError, Outcome, invalid, require};
use crate::filters::{Filters, Matcher};
use crate::text::fold;
use crate::view::View;

/// When a contact was added and last edited, by the clocks of the devices. This is only for people
/// to look at, and never decides which version counts.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Times {
    pub added: Timestamp,
    pub edited: Timestamp,
}

/// Something that an account keeps, as a client encrypts it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[expect(clippy::large_enum_variant, reason = "nearly all of them are contacts")]
pub enum Item {
    Contact(Contact),
    View(View),
}

impl Item {
    pub fn name(&self) -> &str {
        match self {
            Self::Contact(contact) => &contact.name,
            Self::View(view) => &view.name,
        }
    }

    /// Every file that has to stay on the server for it.
    pub fn file_ids(&self) -> Vec<Uuid> {
        match self {
            Self::Contact(contact) => contact.file_ids(),
            Self::View(_) => Vec::new(),
        }
    }
}

/// An item with the revision that the server has of it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Entry {
    pub revision: i64,
    pub times: Times,
    pub item: Item,
}

impl Entry {
    pub fn contact(&self) -> Option<ContactEntry<'_>> {
        match &self.item {
            Item::Contact(contact) => Some(ContactEntry {
                revision: self.revision,
                times: self.times,
                contact,
            }),
            Item::View(_) => None,
        }
    }
}

/// An [`Entry`] that is a contact.
#[derive(Clone, Copy, Debug)]
pub struct ContactEntry<'a> {
    pub revision: i64,
    pub times: Times,
    pub contact: &'a Contact,
}

/// Fields to replace. `null` removes one.
pub type Changes = Map<String, Value>;

/// Something to store. Several of them belong together: all of them are stored, or none.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Write {
    pub id: Uuid,
    /// The revision that this replaces. Zero for something new.
    pub revision: i64,
    /// `None` deletes it.
    pub item: Option<Item>,
}

/// Every contact and view of an account, opened.
#[derive(Clone, Debug, Default)]
pub struct Book {
    entries: BTreeMap<Uuid, Entry>,
}

impl Book {
    pub fn insert(&mut self, id: Uuid, entry: Entry) {
        self.entries.insert(id, entry);
    }

    pub fn remove(&mut self, id: Uuid) {
        self.entries.remove(&id);
    }

    pub fn item(&self, id: Uuid) -> Option<&Entry> {
        self.entries.get(&id)
    }

    /// Contacts and views.
    pub fn items(&self) -> impl Iterator<Item = (Uuid, &Entry)> {
        self.entries.iter().map(|(id, entry)| (*id, entry))
    }

    pub fn get(&self, id: Uuid) -> Outcome<ContactEntry<'_>> {
        let entry = self.item(id).and_then(Entry::contact);
        entry.ok_or(ContactError::Missing)
    }

    /// Whether there is such a contact.
    pub fn contains(&self, id: Uuid) -> bool {
        self.get(id).is_ok()
    }

    pub fn contacts(&self) -> impl Iterator<Item = (Uuid, ContactEntry<'_>)> + Clone {
        let entries = self.entries.iter();
        entries.filter_map(|(id, entry)| Some((*id, entry.contact()?)))
    }

    /// Contacts that are not archived.
    pub fn active(&self) -> impl Iterator<Item = (Uuid, ContactEntry<'_>)> + Clone {
        self.contacts().filter(|(_, entry)| !entry.contact.archived)
    }

    /// The contact, if it still is what the person looked at.
    pub fn current(&self, id: Uuid, revision: i64) -> Outcome<ContactEntry<'_>> {
        let entry = self.get(id)?;
        if entry.revision == revision {
            Ok(entry)
        } else {
            Err(ContactError::Stale)
        }
    }

    /// The times of something that is stored now.
    pub fn times(&self, id: Uuid, now: Timestamp) -> Times {
        let before = self.entries.get(&id);
        Times {
            added: before.map_or(now, |entry| entry.times.added),
            edited: now,
        }
    }

    /// Matching contacts by name. `days` is how far [`Filters::upcoming`] looks ahead.
    pub fn search(
        &self,
        filters: &Filters,
        now: Timestamp,
        today: Date,
        days: u32,
    ) -> Outcome<Vec<(Uuid, ContactEntry<'_>)>> {
        let matcher = Matcher::new(filters, now, today, days.min(MAX_WINDOW))?;
        let mut found: Vec<_> = self
            .contacts()
            .filter(|(_, entry)| matcher.matches(entry))
            .collect();
        found.sort_by_cached_key(|(id, entry)| (fold(&entry.contact.name), *id));
        Ok(found)
    }

    pub fn create(&self, id: Uuid, fields: Changes) -> Outcome<Write> {
        let contact = Contact::parse(Value::Object(without_nulls(fields)))?;
        self.check_links(id, &contact.relationships)?;
        Ok(Write {
            id,
            revision: 0,
            item: Some(Item::Contact(contact)),
        })
    }

    pub fn update(&self, id: Uuid, revision: i64, changes: Changes, today: Date) -> Outcome<Write> {
        require(!changes.is_empty(), "Nothing Was Changed")?;
        let before = self.current(id, revision)?.contact;
        let archives = changes.contains_key("archived") && !changes.contains_key("archived_on");
        let mut contact = apply(before, changes)?;
        if archives {
            contact.archived_on = contact
                .archived
                .then(|| before.archived_on.unwrap_or(today));
        }
        // A stored link can outlive its contact, so only new ones need one.
        let added: Vec<Link> = contact
            .relationships
            .iter()
            .filter(|link| !before.relationships.contains(link))
            .cloned()
            .collect();
        self.check_links(id, &added)?;
        Ok(Write {
            id,
            revision,
            item: Some(Item::Contact(contact)),
        })
    }

    /// Deletes an archived contact for good.
    pub fn delete(&self, id: Uuid, revision: i64) -> Outcome<Write> {
        require(
            self.current(id, revision)?.contact.archived,
            "Archive the Contact Before Deleting It",
        )?;
        Ok(Write {
            id,
            revision,
            item: None,
        })
    }

    fn check_links(&self, id: Uuid, links: &[Link]) -> Outcome<()> {
        for target in links.iter().filter_map(|link| link.id) {
            require(target != id, "A Contact Cannot Be Related to Itself")?;
            require(
                self.contains(target),
                "The Related Contact No Longer Exists",
            )?;
        }
        Ok(())
    }
}

fn without_nulls(fields: Changes) -> Changes {
    fields
        .into_iter()
        .filter(|(_, value)| !value.is_null())
        .collect()
}

/// `contact` with the fields replaced, checked.
pub(crate) fn apply(contact: &Contact, changes: Changes) -> Outcome<Contact> {
    let Ok(Value::Object(mut fields)) = serde_json::to_value(contact) else {
        return Err(invalid("This Contact Cannot Be Changed"));
    };
    fields.extend(changes);
    Contact::parse(Value::Object(without_nulls(fields)))
}
