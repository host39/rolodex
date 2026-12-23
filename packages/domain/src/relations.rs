use std::collections::HashMap;

use serde::Serialize;
use uuid::Uuid;

use crate::book::ContactEntry;
use crate::text::key;

/// Kinds that belong together: if Ana is Ben's parent, then Ben is Ana's child.
pub const PAIRS: [(&str, &str); 7] = [
    ("Spouse", "Spouse"),
    ("Partner", "Partner"),
    ("Parent", "Child"),
    ("Sibling", "Sibling"),
    ("Friend", "Friend"),
    ("Manager", "Report"),
    ("Introduced By", "Introduced"),
];

/// A relationship seen from one contact. It can be stored on either of the two.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Connection {
    /// What the other person is to this contact.
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    /// What this contact is to the other person.
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<Uuid>,
    /// The contact that stores the link, its revision, and the place in its list.
    pub owner: Uuid,
    pub revision: i64,
    pub index: usize,
}

fn inverse(kind: &str) -> Option<&'static str> {
    let kind = key(kind);
    PAIRS
        .iter()
        .flat_map(|(first, second)| [(first, second), (second, first)])
        .find(|(first, _)| key(first) == kind)
        .map(|(_, second)| *second)
}

/// Says what somebody is to a named person.
fn describe(role: &str, name: &str) -> String {
    match key(role).as_str() {
        "introduced" => format!("Introduced by {name}"),
        "introduced by" => format!("Introduced {name}"),
        _ => format!("{role} of {name}"),
    }
}

/// The relationships of every contact that has one, from both sides.
pub fn connect<'a>(
    entries: impl Iterator<Item = (Uuid, ContactEntry<'a>)> + Clone,
) -> HashMap<Uuid, Vec<Connection>> {
    let names: HashMap<Uuid, &str> = entries
        .clone()
        .map(|(id, entry)| (id, entry.contact.name.as_str()))
        .collect();
    let mut found: HashMap<Uuid, Vec<Connection>> = HashMap::new();
    for (id, entry) in entries.clone() {
        for (index, link) in entry.contact.relationships.iter().enumerate() {
            let known = link.id.filter(|target| names.contains_key(target));
            let name = match (&link.name, known) {
                (Some(name), _) => name.as_str(),
                (None, Some(target)) => names[&target],
                (None, None) => "Unavailable Contact",
            };
            found.entry(id).or_default().push(Connection {
                kind: link.kind.clone(),
                name: name.to_owned(),
                label: inverse(&link.kind).map_or_else(
                    || format!("{}: {name}", link.kind),
                    |role| describe(role, name),
                ),
                id: known,
                owner: id,
                revision: entry.revision,
                index,
            });
        }
    }
    for (id, entry) in entries {
        for (index, link) in entry.contact.relationships.iter().enumerate() {
            let Some(target) = link.id.filter(|target| names.contains_key(target)) else {
                continue;
            };
            let kind = inverse(&link.kind);
            let theirs = found.entry(target).or_default();
            // Both of them can store the same relationship.
            let is_stored = kind.is_some_and(|kind| {
                theirs
                    .iter()
                    .any(|other| other.id == Some(id) && key(&other.kind) == key(kind))
            });
            if is_stored {
                continue;
            }
            let label = describe(&link.kind, &entry.contact.name);
            theirs.push(Connection {
                kind: kind.map_or_else(|| label.clone(), str::to_owned),
                name: entry.contact.name.clone(),
                label,
                id: Some(id),
                owner: id,
                revision: entry.revision,
                index,
            });
        }
    }
    found
}
