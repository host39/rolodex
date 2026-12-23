use std::collections::HashMap;

use indexmap::IndexSet;
use jiff::civil::Date;
use serde::Serialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::book::{Book, Changes};
use crate::contact::Contact;
use crate::dates::is_birthday;
use crate::text::key;

/// Most problems that one review shows.
const MAX_FIXES: usize = 100;

/// Something in a contact that is probably a mistake.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Fix {
    pub id: Uuid,
    pub problem: &'static str,
    /// What is wrong, where that is a text.
    pub found: String,
    /// What puts it right. Without it only the person can know that.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changes: Option<Changes>,
}

pub(crate) fn is_email(label: &str) -> bool {
    matches!(key(label).as_str(), "email" | "e-mail")
}

/// Whether mail can go there. One field can hold several addresses.
fn is_address(text: &str) -> bool {
    text.split([',', ';']).all(|address| {
        let address = address.trim();
        !address.contains(char::is_whitespace)
            && address.split_once('@').is_some_and(|(person, site)| {
                let parts: Vec<_> = site.split('.').collect();
                !person.is_empty()
                    && !site.contains('@')
                    && parts.len() > 1
                    && parts.iter().all(|part| !part.is_empty())
            })
    })
}

/// How most contacts spell each label, by its folded form. The first one wins a tie.
fn spellings(book: &Book) -> HashMap<String, &str> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    let tags = || book.active().flat_map(|(_, entry)| &entry.contact.tags);
    for tag in tags() {
        *counts.entry(tag).or_default() += 1;
    }
    let mut usual: HashMap<String, &str> = HashMap::new();
    for tag in tags() {
        let best = usual.entry(key(tag)).or_insert(tag);
        if counts[tag.as_str()] > counts[*best] {
            *best = tag;
        }
    }
    usual
}

fn one_change(field: &str, value: Value) -> Option<Changes> {
    let is_empty = value.as_array().is_some_and(Vec::is_empty);
    let value = if is_empty { Value::Null } else { value };
    Some(Changes::from_iter([(field.to_owned(), value)]))
}

/// Probable mistakes in active contacts.
pub fn fixes(book: &Book, today: Date) -> Vec<Fix> {
    let usual = spellings(book);
    book.active()
        .flat_map(|(id, entry)| {
            let mut found = to_edit(id, entry.contact, today);
            found.extend(lost_links(book, id, entry.contact));
            found.extend(odd_labels(&usual, id, entry.contact));
            found
        })
        .take(MAX_FIXES)
        .collect()
}

fn to_edit(id: Uuid, contact: &Contact, today: Date) -> Vec<Fix> {
    let fix = |problem, found: String| Fix {
        id,
        problem,
        found,
        changes: None,
    };
    let mut fixes = Vec::new();
    if contact.phone_sync && contact.numbers.is_empty() {
        fixes.push(fix("Phone Sync Is On Without a Number", String::new()));
    }
    let emails = contact.custom.iter().filter(|(label, _)| is_email(label));
    fixes.extend(
        emails
            .filter(|(_, address)| !is_address(address))
            .map(|(_, address)| fix("This Is No Email Address", address.clone())),
    );
    fixes.extend(
        contact
            .dates
            .iter()
            .filter(|(label, date)| is_birthday(label) && **date > today)
            .map(|(_, date)| fix("The Birthday Is in the Future", date.to_string())),
    );
    fixes
}

fn lost_links(book: &Book, id: Uuid, contact: &Contact) -> Option<Fix> {
    let links = contact.relationships.iter();
    let (kept, lost): (Vec<_>, Vec<_>) =
        links.partition(|link| link.id.is_none_or(|target| book.contains(target)));
    let kinds: Vec<&str> = lost.iter().map(|link| link.kind.as_str()).collect();
    (!lost.is_empty()).then(|| Fix {
        id,
        problem: "Linked to a Deleted Contact",
        found: kinds.join(", "),
        changes: one_change("relationships", json!(kept)),
    })
}

fn odd_labels(usual: &HashMap<String, &str>, id: Uuid, contact: &Contact) -> Option<Fix> {
    let better = |tag: &String| usual[&key(tag)];
    let odd: Vec<&str> = contact
        .tags
        .iter()
        .filter(|tag| better(tag) != tag.as_str())
        .map(String::as_str)
        .collect();
    let tags: IndexSet<&str> = contact.tags.iter().map(better).collect();
    (!odd.is_empty()).then(|| Fix {
        id,
        problem: "Most Contacts Spell This Label Differently",
        found: odd.join(", "),
        changes: one_change("tags", json!(tags)),
    })
}
