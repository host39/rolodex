//! What the screens show and change. The rules are in `rolodex-domain`.

use std::collections::{BTreeMap, HashMap};

use jiff::Timestamp;
use jiff::civil::Date;
use rolodex_domain::{
    Birthday, Changes, Connection, Contact, ContactEntry, Duplicate, Facets, Filters, Fix,
    Occurrence, PAIRS, Question, Shared, View, answer, birthdays, caller_name, connect, duplicates,
    facets, fixes, merge, plan_merge, read_proposal, upcoming_dates,
};
use serde::Serialize;
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::device::Device;
use crate::error::{ClientError, Outcome};
use crate::files::random_id;
use crate::state::{Client, State};

/// A contact with its id and revision.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactView {
    pub id: Uuid,
    pub revision: i64,
    pub added: Timestamp,
    pub edited: Timestamp,
    pub data: Contact,
    /// The file to show for the contact: the small copy of the first photo, if there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photo: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upcoming: Option<Vec<Occurrence>>,
    /// The server does not have the latest change yet.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_waiting: bool,
}

impl ContactView {
    fn new(id: Uuid, entry: ContactEntry<'_>) -> Self {
        Self {
            id,
            revision: entry.revision,
            added: entry.times.added,
            edited: entry.times.edited,
            photo: entry
                .contact
                .photos
                .first()
                .map(|photo| photo.preview.unwrap_or(photo.id)),
            data: entry.contact.clone(),
            upcoming: None,
            is_waiting: false,
        }
    }

    /// Without what only the page of the contact shows.
    fn summarize(id: Uuid, entry: ContactEntry<'_>) -> Self {
        let mut view = Self::new(id, entry);
        view.data.notes = None;
        view.data.photos.clear();
        view.data.attachments.clear();
        view
    }
}

/// Everybody who is not archived, and what the filters offer.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub records: Vec<ContactView>,
    pub links: HashMap<Uuid, Vec<Connection>>,
    pub facets: Facets,
    pub duplicates: Vec<Duplicate>,
    pub fixes: Vec<Fix>,
    pub views: Vec<SavedView>,
    pub relationship_pairs: [(&'static str, &'static str); PAIRS.len()],
}

/// Filters under a name.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SavedView {
    pub id: Uuid,
    pub name: String,
    pub filters: Filters,
}

/// What a merge would do, for the person to confirm.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MergeReview {
    /// Fields of the first contact that change.
    pub changes: Map<String, Value>,
    pub conflicts: Vec<String>,
    pub primary_revision: i64,
    pub secondary_revision: i64,
}

/// What an assistant suggests, for the person to confirm.
#[derive(Clone, Debug, Serialize)]
pub struct ProposalReview {
    pub id: Uuid,
    pub name: String,
    pub current: Map<String, Value>,
    pub changes: Changes,
}

pub(crate) fn to_fields(value: &impl Serialize) -> Outcome<Map<String, Value>> {
    match serde_json::to_value(value) {
        Ok(Value::Object(fields)) => Ok(fields),
        _ => Err(ClientError::NotUnderstood),
    }
}

impl State {
    fn read(&self, id: Uuid) -> Outcome<ContactView> {
        self.key()?;
        let mut view = ContactView::new(id, self.book.get(id)?);
        view.is_waiting = self.waiting.contains_key(&id);
        Ok(view)
    }
}

impl<D: Device> Client<D> {
    pub fn read_overview(&self, today: Date) -> Outcome<Overview> {
        let state = self.state.borrow();
        state.key()?;
        let book = &state.book;
        let found = book.search(&Filters::default(), self.device.now(), Date::MIN, 1)?;
        Ok(Overview {
            records: found
                .into_iter()
                .map(|(id, entry)| ContactView::summarize(id, entry))
                .collect(),
            links: connect(book.active()),
            facets: facets(book.active().map(|(_, entry)| entry.contact)),
            duplicates: duplicates(book),
            fixes: fixes(book, today),
            views: book
                .views()
                .into_iter()
                .map(|(id, view)| SavedView {
                    id,
                    name: view.name.clone(),
                    filters: view.filters.clone(),
                })
                .collect(),
            relationship_pairs: PAIRS,
        })
    }

    /// Whose birthday is at most `days` away.
    pub fn read_birthdays(&self, today: Date, days: u32) -> Outcome<Vec<Birthday>> {
        let state = self.state.borrow();
        state.key()?;
        Ok(birthdays(&state.book, today, days))
    }

    /// What the phone's own contacts should hold, as a JSON object by id.
    pub fn read_caller_names(&self) -> Outcome<Value> {
        let state = self.state.borrow();
        state.key()?;
        let names = state
            .book
            .active()
            .filter_map(|(id, entry)| Some((id, caller_name(entry.contact)?)));
        serde_json::to_value(names.collect::<BTreeMap<_, _>>())
            .map_err(|_| ClientError::NotUnderstood)
    }

    /// Matching contacts by name. `days` is how far a filter for coming dates looks ahead.
    pub fn search(&self, filters: &Filters, today: Date, days: u32) -> Outcome<Vec<ContactView>> {
        let state = self.state.borrow();
        state.key()?;
        state
            .book
            .search(filters, self.device.now(), today, days)?
            .into_iter()
            .map(|(id, entry)| {
                let mut view = ContactView::summarize(id, entry);
                if filters.upcoming == Some(true) {
                    view.upcoming = Some(upcoming_dates(entry.contact, today, days)?);
                }
                Ok(view)
            })
            .collect()
    }

    pub fn read_contact(&self, id: Uuid) -> Outcome<ContactView> {
        self.state.borrow().read(id)
    }

    pub async fn create_contact(&self, fields: Changes) -> Outcome<ContactView> {
        let id = random_id();
        let write = self.state.borrow().book.create(id, fields)?;
        self.store(vec![write]).await?;
        self.read_contact(id)
    }

    pub async fn update_contact(
        &self,
        id: Uuid,
        revision: i64,
        changes: Changes,
        today: Date,
    ) -> Outcome<ContactView> {
        let write = self
            .state
            .borrow()
            .book
            .update(id, revision, changes, today)?;
        self.store(vec![write]).await?;
        self.read_contact(id)
    }

    /// Deletes an archived contact with its photos and files.
    pub async fn delete_contact(&self, id: Uuid, revision: i64) -> Outcome<()> {
        let write = self.state.borrow().book.delete(id, revision)?;
        self.store(vec![write]).await
    }

    /// Saves filters under a name, in place of a view with the same name or filters.
    pub async fn save_view(&self, view: View) -> Outcome<()> {
        let write = {
            let state = self.state.borrow();
            state.key()?;
            state.book.save_view(random_id(), view)?
        };
        self.store(vec![write]).await
    }

    pub async fn delete_view(&self, id: Uuid) -> Outcome<()> {
        let write = self.state.borrow().book.delete_view(id)?;
        self.store(vec![write]).await
    }

    pub fn review_merge(&self, primary: Uuid, secondary: Uuid) -> Outcome<MergeReview> {
        let state = self.state.borrow();
        state.key()?;
        let plan = plan_merge(&state.book, primary, secondary)?;
        let first = state.book.get(primary)?;
        let before = to_fields(first.contact)?;
        let mut changes = to_fields(&plan.merged)?;
        changes.retain(|field, value| before.get(field) != Some(value));
        Ok(MergeReview {
            changes,
            conflicts: plan.conflicts,
            primary_revision: first.revision,
            secondary_revision: state.book.get(secondary)?.revision,
        })
    }

    /// Merges two contacts as the person reviewed them, each with its revision.
    pub async fn merge_contacts(
        &self,
        primary: (Uuid, i64),
        secondary: (Uuid, i64),
        today: Date,
    ) -> Outcome<ContactView> {
        let writes = merge(&self.state.borrow().book, primary, secondary, today)?;
        self.store(writes).await?;
        self.read_contact(primary.0)
    }

    /// Answers an assistant with what the person shares. Only while this device is unlocked.
    pub fn answer_assistant(
        &self,
        shared: &Shared,
        question: &Question,
        today: Date,
    ) -> Outcome<Value> {
        let state = self.state.borrow();
        state.key()?;
        Ok(answer(&state.book, shared, question, today)?)
    }

    pub fn review_proposal(&self, text: &str, today: Date) -> Outcome<ProposalReview> {
        let proposal = read_proposal(text)?;
        let state = self.state.borrow();
        state.key()?;
        let changes = proposal.changes;
        // Finds out now whether it could be saved.
        state
            .book
            .update(proposal.id, proposal.revision, changes.clone(), today)?;
        let contact = state.book.get(proposal.id)?.contact;
        let mut current = to_fields(contact)?;
        current.retain(|field, _| changes.contains_key(field));
        Ok(ProposalReview {
            id: proposal.id,
            name: contact.name.clone(),
            current,
            changes,
        })
    }

    pub async fn apply_proposal(&self, text: &str, today: Date) -> Outcome<ContactView> {
        let proposal = read_proposal(text)?;
        self.update_contact(proposal.id, proposal.revision, proposal.changes, today)
            .await
    }
}
