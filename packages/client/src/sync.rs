//! The exchange of encrypted contacts. The server decides nothing: it hands out what changed, and
//! it refuses a write that replaces another revision than its current one.

use std::collections::{BTreeSet, HashSet};

use jiff::Timestamp;
use rolodex_contracts::{
    AcceptedWrite, MAX_SEALED, OutdatedResponse, RecordState, RecordWrite, RecordsResponse, Sealed,
    WriteRequest, WriteResponse,
};
use rolodex_domain::{Contact, ContactError, Entry, Times, Write};
use rsauth::vault::{Envelope, Keys, OsRandom};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::device::{Device, Method};
use crate::error::{ClientError, Outcome};
use crate::keys::Access;
use crate::state::{Client, State, read};
use crate::waiting::Meeting;

/// Part of every encryption, so that nothing else ever opens as a contact.
pub const RECORD_LABEL: &str = "rolodex/record/v1";
const KIND: &str = "contact";

/// A contact as it is encrypted.
#[derive(Deserialize)]
pub(crate) struct Version {
    /// Goes up with each change, so that an older copy is noticed. The server could give any
    /// revision to it.
    pub edit: i64,
    #[serde(flatten)]
    pub times: Times,
    pub contact: Contact,
}

#[derive(Serialize)]
struct NewVersion<'a> {
    edit: i64,
    #[serde(flatten)]
    times: Times,
    contact: &'a Contact,
}

/// A [`Write`] with its times.
pub(crate) struct Change {
    pub id: Uuid,
    pub revision: i64,
    pub entry: Option<Entry>,
}

fn seal(keys: &Keys, id: Uuid, edit: i64, entry: &Entry) -> Outcome<Sealed> {
    let version = NewVersion {
        edit,
        times: entry.times,
        contact: &entry.contact,
    };
    let Envelope { kid, sealed, .. } =
        keys.seal_value(&mut OsRandom, RECORD_LABEL, KIND, &id.to_string(), &version)?;
    if sealed.len() > MAX_SEALED {
        let reason = "This Contact Is Too Long to Save";
        return Err(ContactError::Invalid(reason.to_owned()).into());
    }
    Ok(Sealed { kid, sealed })
}

impl Version {
    pub fn into_entry(self, revision: i64) -> Entry {
        Entry {
            revision,
            times: self.times,
            contact: self.contact,
        }
    }
}

/// The key that made something, if it is one of these.
pub(crate) fn find_key<'a>(keys: &'a [Keys], kid: &str) -> Option<&'a Keys> {
    keys.iter().find(|keys| keys.kid().to_string() == kid)
}

/// `None` for a record that does not open here, or that a newer app wrote.
pub(crate) fn open(keys: &[Keys], id: Uuid, body: &Sealed) -> Option<Version> {
    let envelope = Envelope {
        kid: body.kid.clone(),
        sealed: body.sealed.clone(),
    };
    find_key(keys, &body.kid)?
        .open_value(RECORD_LABEL, KIND, &id.to_string(), &envelope)
        .ok()
}

/// Something to store. `edit` belongs to the contact.
pub(crate) fn to_write(
    keys: &Keys,
    id: Uuid,
    revision: i64,
    edit: i64,
    entry: Option<&Entry>,
) -> Outcome<RecordWrite> {
    Ok(RecordWrite {
        id,
        revision,
        body: entry.map(|entry| seal(keys, id, edit, entry)).transpose()?,
        files: entry
            .map(|entry| entry.contact.file_ids())
            .unwrap_or_default(),
    })
}

impl State {
    /// The keys that something from the server may have. Once everything has the current one,
    /// whoever found an earlier one cannot make anything that this device believes.
    pub fn trusted(&self) -> &[Keys] {
        let current = self.keys.first().map(|keys| keys.kid().to_string());
        if current.is_some() && self.settled == current {
            &self.keys[..1]
        } else {
            &self.keys
        }
    }

    fn stamp(&self, write: Write, now: Timestamp) -> Change {
        let Write {
            id,
            revision,
            contact,
        } = write;
        let times = self.book.times(id, now);
        Change {
            id,
            revision,
            entry: contact.map(|contact| Entry {
                revision,
                times,
                contact,
            }),
        }
    }

    /// The version of a contact that the server has, as far as this device knows.
    pub fn edit(&self, id: Uuid) -> i64 {
        self.edits.get(&id).copied().unwrap_or_default()
    }

    /// Takes over records that `keys` encrypted, from the server or from the device.
    fn take(&mut self, keys: &[Keys], records: &[RecordState]) -> Taken {
        let mut gone = BTreeSet::new();
        let mut waiting = BTreeSet::new();
        let mut rescued = BTreeSet::new();
        for record in records {
            let version = record
                .body
                .as_ref()
                .and_then(|body| open(keys, record.id, body));
            match self.meet(record, version.as_ref(), &mut waiting) {
                Meeting::Take => {}
                Meeting::Keep => continue,
            }
            let before: BTreeSet<Uuid> = match self.book.get(record.id) {
                Ok(entry) if entry.revision >= record.revision => continue,
                Ok(entry) => entry.contact.file_ids().into_iter().collect(),
                Err(_) => BTreeSet::new(),
            };
            if let Some(version) = &version
                && self.rescue(record, version)
            {
                rescued.insert(record.id);
                continue;
            }
            let after = version
                .as_ref()
                .map(|version| version.contact.file_ids())
                .unwrap_or_default();
            gone.extend(before.into_iter().filter(|id| !after.contains(id)));
            self.changes += 1;
            self.unreadable.remove(&record.id);
            match version {
                Some(version) => {
                    let edit = version.edit.max(self.edit(record.id));
                    self.edits.insert(record.id, edit);
                    self.book
                        .insert(record.id, version.into_entry(record.revision));
                }
                None => {
                    self.edits.remove(&record.id);
                    self.book.remove(record.id);
                    if record.body.is_some() {
                        self.unreadable.insert(record.id);
                    }
                }
            }
        }
        Taken {
            gone: self.find_unused(gone),
            waiting,
            rescued,
        }
    }

    /// Those of the files that no contact has. A merge moves files to another contact.
    pub fn find_unused(&self, files: impl IntoIterator<Item = Uuid>) -> Vec<Uuid> {
        let mut files: Vec<Uuid> = files.into_iter().collect();
        if !files.is_empty() {
            let kept: HashSet<Uuid> = self
                .book
                .entries()
                .flat_map(|(_, entry)| entry.contact.file_ids())
                .collect();
            files.retain(|id| !kept.contains(id));
        }
        files
    }
}

/// What the device has to do after the book took over records.
struct Taken {
    /// Files that no contact has anymore.
    gone: Vec<Uuid>,
    /// Changes that wait differently now, or no longer.
    waiting: BTreeSet<Uuid>,
    /// Contacts that wait now, because the server came with an older copy.
    rescued: BTreeSet<Uuid>,
}

impl<D: Device> Client<D> {
    /// Opens the contacts that the device kept.
    pub(crate) async fn restore(&self) -> Outcome<()> {
        let user_id = self.user_id()?;
        let meta = self.device.load_meta(user_id).await?;
        let records = self.device.load_records(user_id).await?;
        self.restore_waiting().await?;
        let taken = {
            let mut state = self.state.borrow_mut();
            let keys = state.keys.clone();
            let taken = state.take(&keys, &records);
            if let Some(meta) = meta {
                state.cursor = meta.cursor;
                state.uploads = meta.uploads;
                state.settled = meta.settled;
            }
            taken
        };
        self.save_waiting(&taken.waiting).await?;
        self.drop_unused_uploads().await?;
        self.save_meta().await
    }

    /// Reads what other devices changed, and sends what waits here. Goes on with a replacement of
    /// the key that stopped.
    /// Returns whether contacts changed here.
    pub async fn sync(&self) -> Outcome<bool> {
        let before = self.state.borrow().changes;
        if self.check().await? != Access::Unlocked {
            return Err(ClientError::Locked);
        }
        if self.pull().await? && !self.is_settled() {
            self.renew().await?;
            self.pull().await?;
        }
        self.send_waiting().await?;
        Ok(self.state.borrow().changes != before)
    }

    /// Returns whether something needs the current key.
    pub(crate) async fn pull(&self) -> Outcome<bool> {
        let user_id = self.user_id()?;
        let mut anew = false;
        loop {
            let cursor = self.state.borrow().cursor.clone();
            let path = cursor.as_ref().map_or_else(
                || "/api/v1/records".to_owned(),
                |cursor| format!("/api/v1/records?cursor={cursor}"),
            );
            let page: RecordsResponse = match self.get(&path).await {
                // The server was restored from a backup, or lost its data.
                Err(error) if error.has_code("CURSOR_UNKNOWN") && cursor.is_some() => {
                    let waiting = self.state.borrow_mut().restart();
                    self.save_waiting(&waiting).await?;
                    anew = true;
                    continue;
                }
                page => page?,
            };
            let taken = {
                let mut state = self.state.borrow_mut();
                // Locked while the answer was on its way.
                state.key()?;
                state.cursor = Some(page.cursor);
                let keys = state.trusted().to_vec();
                let taken = state.take(&keys, &page.records);
                if !page.more && !page.outdated {
                    state.settled = keys.first().map(|keys| keys.kid().to_string());
                }
                taken
            };
            // Before the older copies take their place on the device.
            self.save_waiting(&taken.rescued).await?;
            let meta = self.meta();
            self.device
                .save(user_id, &meta, &page.records, anew || cursor.is_none())
                .await?;
            anew = false;
            self.save_waiting(&taken.waiting).await?;
            self.drop_files(&taken.gone).await?;
            if !page.more {
                return Ok(page.outdated);
            }
        }
    }

    fn is_settled(&self) -> bool {
        self.state.borrow().trusted().len() == 1
    }

    /// Encrypts with the current key what an earlier one encrypted.
    async fn renew(&self) -> Outcome<()> {
        let keys = self.state.borrow().keys.clone();
        let current = keys.first().ok_or(ClientError::Locked)?;
        let mut after = 0;
        let mut tried = HashSet::new();
        loop {
            let page: OutdatedResponse =
                self.get(&format!("/api/v1/outdated?after={after}")).await?;
            let files: Vec<Uuid> = page
                .files
                .iter()
                .map(|file| file.id)
                .filter(|id| tried.insert(*id))
                .collect();
            if page.records.is_empty() && files.is_empty() {
                return Ok(());
            }
            for id in files {
                match self.renew_file(&keys, id).await {
                    // It was deleted meanwhile, or does not open with any key.
                    Err(ClientError::Vault { .. }) => {}
                    Err(error) if error.has_code("ENTITY_NOT_FOUND") => {}
                    result => result?,
                }
            }
            for record in page.records {
                after = after.max(record.revision);
                let version = record
                    .body
                    .as_ref()
                    .and_then(|body| open(&keys, record.id, body));
                let Some(version) = version else {
                    continue;
                };
                let (edit, revision) = (version.edit, record.revision);
                let entry = version.into_entry(revision);
                let write = to_write(current, record.id, revision, edit, Some(&entry))?;
                match self.send_writes(vec![write]).await {
                    // Another device was faster.
                    Err(error) if error.has_code("RECORD_CHANGED") => {}
                    result => drop(result?),
                }
            }
        }
    }

    pub(crate) async fn send_writes(
        &self,
        writes: Vec<RecordWrite>,
    ) -> Outcome<Vec<AcceptedWrite>> {
        let request = WriteRequest { writes };
        let body = self
            .write(Method::Post, "/api/v1/records", &request)
            .await?;
        Ok(read::<WriteResponse>(&body)?.accepted)
    }

    /// Stores all of the writes or none, first on the server and then here. Without a connection
    /// they wait here.
    pub(crate) async fn store(&self, writes: Vec<Write>) -> Outcome<()> {
        let now = self.device.now();
        let (changes, sealed) = {
            let state = self.state.borrow();
            let keys = state.key()?;
            let changes: Vec<Change> = writes
                .into_iter()
                .map(|write| state.stamp(write, now))
                .collect();
            let waits = |change: &Change| state.waiting.contains_key(&change.id);
            // A file can wait although the connection is back.
            let has_upload = changes
                .iter()
                .filter_map(|change| change.entry.as_ref())
                .flat_map(|entry| entry.contact.file_ids())
                .any(|id| state.uploads.contains(&id));
            let sealed = match has_upload || changes.iter().any(waits) {
                true => None,
                false => Some(
                    changes
                        .iter()
                        .map(|change| {
                            let edit = state.edit(change.id) + 1;
                            let entry = change.entry.as_ref();
                            to_write(&keys, change.id, change.revision, edit, entry)
                        })
                        .collect::<Outcome<Vec<_>>>()?,
                ),
            };
            (changes, sealed)
        };
        let Some(sealed) = sealed else {
            self.wait(changes).await?;
            return self.send_or_wait().await;
        };
        match self.send_writes(sealed.clone()).await {
            Ok(accepted) => self.keep(sealed, &accepted).await,
            // If only the answer got lost, the next sync finds the same on the server.
            Err(ClientError::Unreachable) => self.wait(changes).await,
            Err(error) if error.has_code("RECORD_CHANGED") => {
                self.sync().await?;
                Err(ContactError::Stale.into())
            }
            Err(error) if error.has_code("ENCRYPTION_KEY_REPLACED") => {
                self.check().await?;
                Err(ClientError::Locked)
            }
            Err(error) => Err(error),
        }
    }

    pub(crate) async fn keep(
        &self,
        writes: Vec<RecordWrite>,
        accepted: &[AcceptedWrite],
    ) -> Outcome<()> {
        let records: Vec<RecordState> = writes
            .into_iter()
            .zip(accepted)
            .map(|(write, accepted)| RecordState {
                id: write.id,
                revision: accepted.revision,
                body: write.body,
            })
            .collect();
        let user_id = self.user_id()?;
        let taken = {
            let mut state = self.state.borrow_mut();
            let keys = state.keys.clone();
            state.take(&keys, &records)
        };
        let meta = self.meta();
        self.device.save(user_id, &meta, &records, false).await?;
        self.save_waiting(&taken.waiting).await?;
        self.drop_files(&taken.gone).await
    }
}
