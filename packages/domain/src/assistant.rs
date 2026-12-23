use std::collections::BTreeSet;

use jiff::civil::Date;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::book::{Book, Changes, ContactEntry};
use crate::error::{ContactError, Outcome, require};
use crate::proposal::{FIELDS, MAX_PROPOSAL, UNVERIFIED};
use crate::text::fold;

/// How many people an assistant can know.
const MAX_SHARED: usize = 25;

/// Whom and what the person shares with an assistant. Notes, relationships, photos and files are
/// not in [`FIELDS`], so nobody can share them.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Shared {
    pub contacts: BTreeSet<Uuid>,
    pub fields: BTreeSet<String>,
}

/// What an assistant asks for.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(
    tag = "tool",
    content = "arguments",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Question {
    Search {
        query: String,
    },
    Lookup {
        id: Uuid,
    },
    Propose {
        id: Uuid,
        revision: i64,
        changes: Changes,
    },
}

impl Shared {
    fn check(&self) -> Outcome<()> {
        require(
            self.contacts.len() <= MAX_SHARED,
            &format!("An Assistant Can Know {MAX_SHARED} Contacts at Most"),
        )?;
        require(
            self.fields
                .iter()
                .all(|field| FIELDS.contains(&field.as_str())),
            "This Field Cannot Be Shared With an Assistant",
        )
    }

    /// The contact, if it is shared. Others look like they do not exist.
    fn find<'a>(&self, book: &'a Book, id: Uuid) -> Outcome<ContactEntry<'a>> {
        if !self.contacts.contains(&id) {
            return Err(ContactError::Missing);
        }
        let entry = book.get(id)?;
        if entry.contact.archived {
            return Err(ContactError::Missing);
        }
        Ok(entry)
    }

    fn project(&self, entry: ContactEntry<'_>) -> Map<String, Value> {
        let Ok(Value::Object(mut fields)) = serde_json::to_value(entry.contact) else {
            return Map::new();
        };
        fields.retain(|field, _| self.fields.contains(field));
        fields
    }
}

fn write_words(value: &Value, text: &mut String) {
    match value {
        Value::String(word) => {
            text.push_str(word);
            text.push('\n');
        }
        Value::Array(values) => values.iter().for_each(|value| write_words(value, text)),
        Value::Object(values) => {
            for (label, value) in values {
                text.push_str(label);
                text.push('\n');
                write_words(value, text);
            }
        }
        _ => {}
    }
}

/// Answers an assistant with nothing but what is shared. It never changes a contact.
pub fn answer(book: &Book, shared: &Shared, question: &Question, today: Date) -> Outcome<Value> {
    shared.check()?;
    match question {
        Question::Search { query } => {
            let query = fold(query);
            let mut matches = Vec::new();
            for id in &shared.contacts {
                let Ok(entry) = shared.find(book, *id) else {
                    continue;
                };
                let fields = shared.project(entry);
                let mut text = String::new();
                fields
                    .values()
                    .for_each(|value| write_words(value, &mut text));
                let text = fold(&text);
                // Only shared fields count, so a match tells nothing about the others.
                if query.split_whitespace().all(|word| text.contains(word)) {
                    let mut found = json!({ "id": id, "revision": entry.revision });
                    if let Some(name) = fields.get("name") {
                        found["name"] = name.clone();
                    }
                    matches.push(found);
                }
            }
            Ok(json!({ "matches": matches }))
        }
        Question::Lookup { id } => {
            let entry = shared.find(book, *id)?;
            Ok(json!({ "id": id, "revision": entry.revision, "fields": shared.project(entry) }))
        }
        Question::Propose {
            id,
            revision,
            changes,
        } => {
            shared.find(book, *id)?;
            require(
                changes.keys().all(|field| shared.fields.contains(field)),
                "This Suggestion Changes Something That Is Not Shared",
            )?;
            // Finds out now whether it could be saved.
            book.update(*id, *revision, changes.clone(), today)?;
            let proposal = json!({
                "status": UNVERIFIED, "id": id, "revision": revision, "changes": changes,
            });
            require(
                proposal.to_string().len() <= MAX_PROPOSAL,
                "This Suggestion Is Too Long",
            )?;
            Ok(proposal)
        }
    }
}
