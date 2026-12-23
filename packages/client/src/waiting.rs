//! Changes that the server does not have yet, because there was no connection. The device keeps
//! them encrypted and sends them later. When another device changed the same contact meanwhile, the
//! person decides.

use std::collections::BTreeSet;

use rolodex_contracts::{MAX_WRITES, RecordState, RecordWrite};
use rolodex_domain::{Contact, Entry, Times};
use serde::Serialize;
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::contacts::to_fields;
use crate::device::Device;
use crate::error::{ClientError, Outcome};
use crate::files::random_id;
use crate::state::{Client, State};
use crate::sync::{Change, Version, open, to_write};

/// How often sending starts again because another device was faster.
const ATTEMPTS: u32 = 3;
/// Most characters of encrypted contacts in one request, well under what the server takes.
const BATCH: usize = 16 * 1024 * 1024;

/// A change of this device. The book has the contact as it is here, or none once it is deleted.
pub(crate) struct Waiting {
    /// The revision that it replaces.
    pub revision: i64,
    /// The edit that it replaces. The change itself is the next one.
    known: i64,
    /// Nobody changed the contact here. It waits because the server may have lost it.
    is_copy: bool,
    /// What another device made of it meanwhile.
    theirs: Option<Theirs>,
}

struct Theirs {
    revision: i64,
    edit: i64,
    contact: Option<(Times, Contact)>,
}

/// A contact that this and another device changed. Both sides only have the fields that differ,
/// and are missing where the contact was deleted.
#[derive(Clone, Debug, Serialize)]
pub struct Conflict {
    pub id: Uuid,
    pub name: String,
    pub mine: Option<Map<String, Value>>,
    pub theirs: Option<Map<String, Value>>,
}

/// What the server does not have yet.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Unsent {
    /// Contacts with changes, those with a conflict included.
    pub count: usize,
    pub conflicts: Vec<Conflict>,
}

/// How a record from the server meets a change that waits.
pub(crate) enum Meeting {
    /// Nothing waits, or the server has the same by now. The record counts.
    Take,
    /// The change stays, and the book with it.
    Keep,
}

impl Theirs {
    fn contact(&self) -> Option<&Contact> {
        self.contact.as_ref().map(|(_, contact)| contact)
    }
}

impl Waiting {
    fn new(revision: i64, known: i64) -> Self {
        Self {
            revision,
            known,
            is_copy: false,
            theirs: None,
        }
    }

    /// The contact is not the same any more as when it began to wait.
    fn become_change(&mut self) {
        if self.is_copy {
            self.is_copy = false;
            self.known += 1;
        }
    }

    /// `edit` is the one that this device has.
    fn copy(revision: i64, edit: i64) -> Self {
        Self {
            is_copy: true,
            ..Self::new(revision, edit - 1)
        }
    }
}

impl State {
    fn entry(&self, id: Uuid) -> Option<&Entry> {
        self.book.get(id).ok()
    }

    fn mine(&self, id: Uuid) -> Option<&Contact> {
        self.entry(id).map(|entry| &entry.contact)
    }

    /// Looks at a record before the book takes it over. Collects in `changed` whatever the device
    /// has to store again.
    pub fn meet(
        &mut self,
        record: &RecordState,
        version: Option<&Version>,
        changed: &mut BTreeSet<Uuid>,
    ) -> Meeting {
        let contact = version.map(|version| &version.contact);
        let edit = version.map(|version| version.edit).unwrap_or_default();
        let is_same = self.mine(record.id) == contact;
        let Some(waiting) = self.waiting.get_mut(&record.id) else {
            return Meeting::Take;
        };
        if record.revision <= waiting.revision {
            if record.revision == waiting.revision {
                waiting.known = waiting.known.max(edit);
            }
            return Meeting::Keep;
        }
        // Something that does not open here is no reason to lose the change.
        if record.body.is_some() && contact.is_none() {
            return Meeting::Keep;
        }
        changed.insert(record.id);
        let is_newer = version.is_none() || edit > waiting.known + 1;
        if is_same || (waiting.is_copy && is_newer) {
            self.waiting.remove(&record.id);
            return Meeting::Take;
        }
        // Another device encrypted it again and changed nothing, or this is an older copy.
        if contact.is_some() && edit <= waiting.known {
            waiting.theirs = None;
            self.rebase(record.id, record.revision);
            return Meeting::Keep;
        }
        waiting.theirs = Some(Theirs {
            revision: record.revision,
            edit,
            contact: version.map(|version| (version.times, version.contact.clone())),
        });
        self.changes += 1;
        Meeting::Keep
    }

    /// Keeps the contact as it is here when the server comes with an older copy, for example after
    /// a backup was restored. It goes back to the server like a change.
    pub fn rescue(&mut self, record: &RecordState, version: &Version) -> bool {
        let edit = self.edit(record.id);
        if version.edit > edit
            || self
                .mine(record.id)
                .is_none_or(|one| *one == version.contact)
        {
            return false;
        }
        let mut waiting = Waiting::copy(record.revision, edit);
        // Two devices went on from the same backup.
        if version.edit == edit {
            waiting.theirs = Some(Theirs {
                revision: record.revision,
                edit,
                contact: Some((version.times, version.contact.clone())),
            });
        }
        self.waiting.insert(record.id, waiting);
        self.rebase(record.id, record.revision);
        true
    }

    /// Lets a change replace another revision than before.
    fn rebase(&mut self, id: Uuid, revision: i64) {
        if let Some(waiting) = self.waiting.get_mut(&id) {
            waiting.revision = revision;
        }
        if let Some(entry) = self.entry(id).cloned() {
            self.book.insert(id, Entry { revision, ..entry });
        }
        self.changes += 1;
    }

    /// The server lost its history. Every contact waits, until the server turns out to have it.
    pub fn restart(&mut self) -> BTreeSet<Uuid> {
        for waiting in self.waiting.values_mut() {
            waiting.revision = 0;
            waiting.theirs = None;
        }
        let ids: Vec<Uuid> = self.book.entries().map(|(id, _)| id).collect();
        for id in ids {
            let edit = self.edit(id);
            self.waiting
                .entry(id)
                .or_insert_with(|| Waiting::copy(0, edit));
            self.rebase(id, 0);
        }
        let ids = self.waiting.keys().copied().collect();
        self.unreadable.clear();
        self.cursor = None;
        self.changes += 1;
        ids
    }

    /// The next changes to send, with the contacts as they are now.
    fn next_batch(&self) -> Outcome<Vec<(RecordWrite, Option<Contact>)>> {
        let keys = self.key()?;
        let mut length = 0;
        let mut batch = Vec::new();
        let ready = self.waiting.iter().filter(|(_, one)| one.theirs.is_none());
        for (id, waiting) in ready.take(MAX_WRITES) {
            let contact = self.mine(*id).cloned();
            let edit = waiting.known + 1;
            let write = to_write(&keys, *id, waiting.revision, edit, self.entry(*id))?;
            length += write.body.as_ref().map_or(0, |body| body.sealed.len());
            if length > BATCH && !batch.is_empty() {
                break;
            }
            batch.push((write, contact));
        }
        Ok(batch)
    }

    /// The fields in which both sides differ.
    fn describe(&self, id: Uuid, theirs: &Theirs) -> Outcome<Conflict> {
        let mine = self.mine(id);
        let name = mine.or(theirs.contact()).map(|one| one.name.clone());
        let mut mine = mine.map(to_fields).transpose()?;
        let mut other = theirs.contact().map(to_fields).transpose()?;
        if let (Some(mine), Some(other)) = (&mut mine, &mut other) {
            let before = mine.clone();
            mine.retain(|field, value| other.get(field) != Some(value));
            other.retain(|field, value| before.get(field) != Some(value));
        }
        Ok(Conflict {
            id,
            name: name.unwrap_or_default(),
            mine,
            theirs: other,
        })
    }
}

impl<D: Device> Client<D> {
    /// Changes that this device still has to send, and those that need a decision.
    pub fn read_unsent(&self) -> Outcome<Unsent> {
        let state = self.state.borrow();
        state.key()?;
        let conflicts = state.waiting.iter().filter_map(|(id, waiting)| {
            let theirs = waiting.theirs.as_ref()?;
            Some(state.describe(*id, theirs))
        });
        Ok(Unsent {
            count: state.waiting.len(),
            conflicts: conflicts.collect::<Outcome<_>>()?,
        })
    }

    /// Reads the changes that the device kept. The records of the server come after this.
    pub(crate) async fn restore_waiting(&self) -> Outcome<()> {
        let kept = self.device.load_waiting(self.user_id()?).await?;
        let mut state = self.state.borrow_mut();
        for RecordWrite {
            id, revision, body, ..
        } in kept
        {
            let version = body.as_ref().and_then(|body| open(&state.keys, id, body));
            let known = version.as_ref().map_or(0, |version| version.edit - 1);
            match version {
                Some(version) => state.book.insert(id, version.into_entry(revision)),
                // It stays on the device, for when its key is there.
                None if body.is_some() => {
                    state.unreadable.insert(id);
                    continue;
                }
                None => state.book.remove(id),
            }
            state.waiting.insert(id, Waiting::new(revision, known));
        }
        Ok(())
    }

    /// Stores these changes on the device as they are now, or removes those that no longer wait.
    pub(crate) async fn save_waiting(&self, ids: &BTreeSet<Uuid>) -> Outcome<()> {
        if ids.is_empty() {
            return Ok(());
        }
        let user_id = self.user_id()?;
        let (kept, settled) = {
            let state = self.state.borrow();
            let keys = state.key()?;
            let mut kept = Vec::new();
            let mut settled = Vec::new();
            for id in ids {
                match state.waiting.get(id) {
                    Some(one) => {
                        let edit = one.known + 1;
                        kept.push(to_write(&keys, *id, one.revision, edit, state.entry(*id))?);
                    }
                    None => settled.push(*id),
                }
            }
            (kept, settled)
        };
        Ok(self.device.save_waiting(user_id, &kept, &settled).await?)
    }

    /// Keeps changes here until the server can be reached.
    pub(crate) async fn wait(&self, changes: Vec<Change>) -> Outcome<()> {
        let mut ids = BTreeSet::new();
        let gone = {
            let mut state = self.state.borrow_mut();
            let before: BTreeSet<Uuid> = changes
                .iter()
                .filter_map(|change| state.mine(change.id))
                .flat_map(Contact::file_ids)
                .collect();
            for Change {
                id,
                revision,
                entry,
            } in changes
            {
                ids.insert(id);
                let known = state.edit(id);
                let is_new = revision == 0;
                match entry {
                    Some(entry) => state.book.insert(id, entry),
                    None => {
                        state.book.remove(id);
                        // The server never had it.
                        if is_new {
                            state.waiting.remove(&id);
                            continue;
                        }
                    }
                }
                let waiting = state.waiting.entry(id);
                let waiting = waiting.or_insert(Waiting::new(revision, known));
                waiting.become_change();
            }
            state.changes += 1;
            state.find_unused(before)
        };
        self.save_waiting(&ids).await?;
        self.drop_files(&gone).await
    }

    /// Sends what waits. The contacts of the server have been read just before.
    pub(crate) async fn send_waiting(&self) -> Outcome<()> {
        let mut misses = 0;
        loop {
            let batch = self.state.borrow().next_batch()?;
            if batch.is_empty() {
                return Ok(());
            }
            for (write, _) in &batch {
                self.send_files(&write.files).await?;
            }
            let (writes, contacts): (Vec<_>, Vec<_>) = batch.into_iter().unzip();
            let accepted = match self.send_writes(writes.clone()).await {
                Err(error) if error.has_code("RECORD_CHANGED") && misses < ATTEMPTS => {
                    misses += 1;
                    self.pull().await?;
                    continue;
                }
                // A restored server lost files, too.
                Err(error) if error.has_code("FILE_MISSING") && misses < ATTEMPTS => {
                    misses += 1;
                    self.find_lost_files(&writes).await?;
                    continue;
                }
                Err(error) if error.has_code("ENCRYPTION_KEY_REPLACED") => {
                    self.check().await?;
                    return Err(ClientError::Locked);
                }
                accepted => accepted?,
            };
            misses = 0;
            let ids: BTreeSet<Uuid> = writes.iter().map(|write| write.id).collect();
            {
                let mut state = self.state.borrow_mut();
                for (accepted, sent) in accepted.iter().zip(contacts) {
                    if state.mine(accepted.id) == sent.as_ref() {
                        state.waiting.remove(&accepted.id);
                    } else {
                        // It was changed again while this was on its way.
                        state.rebase(accepted.id, accepted.revision);
                        if let Some(waiting) = state.waiting.get_mut(&accepted.id) {
                            waiting.known += 1;
                        }
                    }
                }
            }
            self.keep(writes, &accepted).await?;
            self.save_waiting(&ids).await?;
        }
    }

    /// Sends the files that the server lost again if this device has them, and takes the others out
    /// of their contacts.
    async fn find_lost_files(&self, writes: &[RecordWrite]) -> Outcome<()> {
        let mut ids = BTreeSet::new();
        for write in writes {
            let mut gone = BTreeSet::new();
            for file in &write.files {
                if self.is_stored(*file).await? {
                    continue;
                }
                if self.is_kept(*file).await? {
                    self.state.borrow_mut().uploads.insert(*file);
                } else {
                    gone.insert(*file);
                }
            }
            let mut state = self.state.borrow_mut();
            let Some(mut entry) = state.entry(write.id).filter(|_| !gone.is_empty()).cloned()
            else {
                continue;
            };
            let files = [&mut entry.contact.photos, &mut entry.contact.attachments];
            for files in files {
                files.retain(|file| !gone.contains(&file.id));
                for file in files {
                    file.preview = file.preview.filter(|id| !gone.contains(id));
                }
            }
            entry.revision = write.revision;
            state.book.insert(write.id, entry);
            state.changes += 1;
            if let Some(waiting) = state.waiting.get_mut(&write.id) {
                waiting.become_change();
            }
            ids.insert(write.id);
        }
        self.save_meta().await?;
        self.save_waiting(&ids).await
    }

    /// Ends a conflict. Without `keep_mine`, the change of this device is dropped.
    pub async fn settle(&self, id: Uuid, keep_mine: bool) -> Outcome<()> {
        let mut ids = BTreeSet::from([id]);
        let gone = {
            let mut state = self.state.borrow_mut();
            let state = &mut *state;
            state.key()?;
            let Some(theirs) = state.waiting.get_mut(&id).and_then(|one| one.theirs.take()) else {
                return Ok(());
            };
            let files = state.mine(id).map(Contact::file_ids).unwrap_or_default();
            let mine = state.entry(id).cloned();
            let revision = theirs.revision;
            state.changes += 1;
            match (theirs.contact, mine) {
                (contact, Some(mut mine)) if keep_mine && contact.is_none() => {
                    // What is deleted stays deleted, so this becomes a new contact. The server
                    // also deleted the files.
                    state.waiting.remove(&id);
                    state.book.remove(id);
                    let uploads = &state.uploads;
                    let contact = &mut mine.contact;
                    contact.photos.retain(|file| uploads.contains(&file.id));
                    contact
                        .attachments
                        .retain(|file| uploads.contains(&file.id));
                    let id = random_id();
                    mine.revision = 0;
                    state.book.insert(id, mine);
                    state.waiting.insert(id, Waiting::new(0, 0));
                    ids.insert(id);
                }
                (_, _) if keep_mine => {
                    if let Some(waiting) = state.waiting.get_mut(&id) {
                        waiting.known = theirs.edit;
                    }
                    state.rebase(id, revision);
                }
                (contact, _) => {
                    state.waiting.remove(&id);
                    match contact {
                        Some((times, contact)) => {
                            state.edits.insert(id, theirs.edit);
                            let entry = Entry {
                                revision,
                                times,
                                contact,
                            };
                            state.book.insert(id, entry);
                        }
                        None => state.book.remove(id),
                    }
                }
            }
            state.find_unused(files)
        };
        self.save_waiting(&ids).await?;
        self.drop_files(&gone).await?;
        self.send_or_wait().await
    }

    /// Tries to send at once. Without a connection, the next sync does it.
    pub(crate) async fn send_or_wait(&self) -> Outcome<()> {
        match self.send_waiting().await {
            Err(ClientError::Unreachable) => Ok(()),
            result => result,
        }
    }
}
