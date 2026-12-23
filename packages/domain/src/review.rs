use std::collections::HashMap;

use indexmap::{IndexMap, IndexSet};
use jiff::civil::Date;
use serde::Serialize;
use uuid::Uuid;

use crate::book::{Book, ContactEntry, Item, Write};
use crate::contact::{Contact, Link};
use crate::error::{Outcome, require};
use crate::text::{digits, fold, key};

/// Most pairs that one review shows.
const MAX_PAIRS: usize = 100;

/// Two contacts that can be the same person.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Duplicate {
    pub left: Uuid,
    pub right: Uuid,
    pub reasons: Vec<&'static str>,
}

/// What a merge adds to the first contact, and what it cannot take over because the first one has
/// another value.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MergePlan {
    pub merged: Contact,
    pub conflicts: Vec<String>,
}

fn signals(contact: &Contact) -> Vec<(&'static str, String)> {
    let name = fold(&contact.name);
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut found = vec![("Same Name", name)];
    found.extend(
        contact
            .numbers
            .iter()
            .map(|number| digits(number))
            // Shorter ones are extensions.
            .filter(|number| number.len() >= 7)
            .map(|number| ("Same Phone Number", number)),
    );
    found.extend(
        contact
            .custom
            .iter()
            .filter(|(label, address)| {
                matches!(fold(label).as_str(), "email" | "e-mail") && address.contains('@')
            })
            .map(|(_, address)| ("Same Email", key(address))),
    );
    found
}

/// Active contacts that share a name, a phone number or an email address. Each is compared with
/// the first one that has the value.
pub fn duplicates(book: &Book) -> Vec<Duplicate> {
    let mut first: HashMap<(&str, String), Uuid> = HashMap::new();
    let mut pairs: IndexMap<(Uuid, Uuid), IndexSet<&'static str>> = IndexMap::new();
    for (id, entry) in book.active() {
        for (reason, value) in signals(entry.contact) {
            let other = *first.entry((reason, value)).or_insert(id);
            if other != id {
                pairs.entry((other, id)).or_default().insert(reason);
            }
        }
        if pairs.len() >= MAX_PAIRS {
            break;
        }
    }
    pairs
        .into_iter()
        .take(MAX_PAIRS)
        .map(|((left, right), mut reasons)| {
            reasons.sort_unstable();
            Duplicate {
                left,
                right,
                reasons: reasons.into_iter().collect(),
            }
        })
        .collect()
}

/// Fills in the first contact with what only the second one has.
pub fn plan_merge(book: &Book, primary: Uuid, secondary: Uuid) -> Outcome<MergePlan> {
    let (first, second) = (book.get(primary)?.contact, book.get(secondary)?.contact);
    require(
        primary != secondary && !first.archived && !second.archived,
        "Choose Two Different Active Contacts",
    )?;
    let mut merged = first.clone();
    let mut conflicts = Vec::new();
    if first.name != second.name {
        conflicts.push("name".to_owned());
    }
    for (field, mine, theirs) in [
        ("work", &mut merged.work, &second.work),
        ("employer", &mut merged.employer, &second.employer),
        ("met", &mut merged.met, &second.met),
        ("notes", &mut merged.notes, &second.notes),
    ] {
        match (&mine, theirs) {
            (None, Some(_)) => mine.clone_from(theirs),
            (Some(mine), Some(theirs)) if mine != theirs => conflicts.push(field.to_owned()),
            _ => {}
        }
    }
    merged.starred |= second.starred;
    fill("dates", &mut merged.dates, &second.dates, &mut conflicts);
    fill("custom", &mut merged.custom, &second.custom, &mut conflicts);

    for number in &second.numbers {
        if merged
            .numbers
            .iter()
            .all(|other| digits(other) != digits(number))
        {
            merged.numbers.push(number.clone());
        }
    }
    append(&mut merged.profiles, &second.profiles);
    append(&mut merged.likes, &second.likes);
    append(&mut merged.dislikes, &second.dislikes);
    append(&mut merged.tags, &second.tags);
    append(&mut merged.photos, &second.photos);
    append(&mut merged.attachments, &second.attachments);
    let between = [Some(primary), Some(secondary)];
    append(&mut merged.relationships, &second.relationships);
    merged
        .relationships
        .retain(|link| first.relationships.contains(link) || !between.contains(&link.id));
    merged.validate()?;
    Ok(MergePlan { merged, conflicts })
}

fn append<T: Clone + PartialEq>(list: &mut Vec<T>, more: &[T]) {
    for item in more {
        if !list.contains(item) {
            list.push(item.clone());
        }
    }
}

fn fill<T: Clone + PartialEq>(
    field: &str,
    group: &mut IndexMap<String, T>,
    more: &IndexMap<String, T>,
    conflicts: &mut Vec<String>,
) {
    for (label, value) in more {
        match group.get(label) {
            None => {
                group.insert(label.clone(), value.clone());
            }
            Some(mine) if mine != value => conflicts.push(format!("{field}.{label}")),
            Some(_) => {}
        }
    }
}

/// Merges two contacts that the person reviewed: the first one takes over, links to the second one
/// move to it, and the second one is archived.
pub fn merge(
    book: &Book,
    primary: (Uuid, i64),
    secondary: (Uuid, i64),
    today: Date,
) -> Outcome<Vec<Write>> {
    let first = book.current(primary.0, primary.1)?;
    let second = book.current(secondary.0, secondary.1)?;
    let mut merged = plan_merge(book, primary.0, secondary.0)?.merged;
    // Neither the second contact nor deleted ones.
    merged.relationships.retain(|link| {
        link.id
            .is_none_or(|id| id != secondary.0 && book.contains(id))
    });
    let mut writes = Vec::new();
    if merged != *first.contact {
        writes.push(replace(primary.0, first, merged));
    }
    for (id, entry) in book.contacts() {
        let links = &entry.contact.relationships;
        if [primary.0, secondary.0].contains(&id)
            || links.iter().all(|link| link.id != Some(secondary.0))
        {
            continue;
        }
        let mut contact = entry.contact.clone();
        contact.relationships = Vec::with_capacity(links.len());
        for link in links {
            let link = if link.id == Some(secondary.0) {
                Link::to(link.kind.clone(), primary.0)
            } else {
                link.clone()
            };
            if !contact.relationships.contains(&link) {
                contact.relationships.push(link);
            }
        }
        writes.push(replace(id, entry, contact));
    }
    let mut archived = second.contact.clone();
    archived.archived = true;
    archived.archived_on = Some(today);
    writes.push(replace(secondary.0, second, archived));
    Ok(writes)
}

fn replace(id: Uuid, entry: ContactEntry<'_>, contact: Contact) -> Write {
    Write {
        id,
        revision: entry.revision,
        item: Some(Item::Contact(contact)),
    }
}
