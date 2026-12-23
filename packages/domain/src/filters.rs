use std::collections::HashMap;
use std::collections::HashSet;

use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use crate::book::ContactEntry;
use crate::contact::Contact;
use crate::dates::{is_birthday, upcoming_dates};
use crate::error::{Outcome, require};
use crate::text::{check_text, digits, fold, key};

/// How long ago somebody last edited a contact.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LastEdited {
    PastWeek,
    PastMonth,
    PastYear,
    OverYearAgo,
}

impl LastEdited {
    fn matches(self, edited: Timestamp, now: Timestamp) -> bool {
        let is_past =
            |days: i64| now.duration_since(edited) <= SignedDuration::from_hours(24 * days);
        match self {
            Self::PastWeek => is_past(7),
            Self::PastMonth => is_past(30),
            Self::PastYear => is_past(365),
            Self::OverYearAgo => !is_past(365),
        }
    }
}

/// What the list shows. A filter with several texts matches any of them, and different filters
/// narrow the list together.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct Filters {
    /// Every word has to occur somewhere in the contact.
    pub q: String,
    pub archived: bool,
    pub starred: Option<bool>,
    #[serde(rename = "phone_sync")]
    pub phone_sync: Option<bool>,
    pub has_photo: Option<bool>,
    pub upcoming: Option<bool>,
    pub has_birthday: Option<bool>,
    pub birthday_month: Option<i8>,
    pub last_edited: Option<LastEdited>,
    pub met: Vec<String>,
    pub tag: Vec<String>,
    pub relationship: Vec<String>,
    /// Part of the company's name.
    pub employer: Vec<String>,
    /// Part of the City field.
    pub city: Vec<String>,
    /// The name of a custom field.
    pub has_custom: Vec<String>,
}

/// [`Filters`] prepared for many contacts.
pub(crate) struct Matcher {
    words: Vec<String>,
    filters: Filters,
    now: Timestamp,
    today: Date,
    days: u32,
}

impl Matcher {
    pub fn new(filters: &Filters, now: Timestamp, today: Date, days: u32) -> Outcome<Self> {
        require(
            filters.q.chars().count() <= 512,
            "The Search Is Longer Than 512 Characters",
        )?;
        require(
            filters
                .birthday_month
                .is_none_or(|month| (1..=12).contains(&month)),
            "Choose a Month From 1 to 12",
        )?;
        // Also checks `days`.
        upcoming_dates(&Contact::default(), today, days)?;
        let mut filters = filters.clone();
        for texts in [
            &mut filters.met,
            &mut filters.tag,
            &mut filters.relationship,
            &mut filters.employer,
            &mut filters.city,
            &mut filters.has_custom,
        ] {
            require(texts.len() <= 100, "Choose Up to 100 Values for a Filter")?;
            for text in texts {
                check_text("A Filter", text, 4096)?;
                *text = key(text);
            }
        }
        Ok(Self {
            words: fold(&filters.q)
                .split_whitespace()
                .map(str::to_owned)
                .collect(),
            filters,
            now,
            today,
            days,
        })
    }

    pub fn matches(&self, entry: &ContactEntry<'_>) -> bool {
        let contact = entry.contact;
        let is_edited = |wanted: LastEdited| wanted.matches(entry.times.edited, self.now);
        self.filters.last_edited.is_none_or(is_edited)
            && self.matches_flags(contact)
            && self.matches_texts(contact)
            && self.matches_words(contact)
    }

    fn matches_flags(&self, contact: &Contact) -> bool {
        let Filters {
            archived,
            starred,
            phone_sync,
            has_photo,
            upcoming,
            has_birthday,
            birthday_month,
            ..
        } = self.filters;
        let is = |wanted: Option<bool>, actual: bool| wanted.is_none_or(|wanted| wanted == actual);
        contact.archived == archived
            && is(starred, contact.starred)
            && is(phone_sync, contact.phone_sync)
            && is(has_photo, !contact.photos.is_empty())
            && is(
                has_birthday,
                contact.dates.keys().any(|label| is_birthday(label)),
            )
            && upcoming.is_none_or(|wanted| {
                upcoming_dates(contact, self.today, self.days)
                    .is_ok_and(|dates| wanted != dates.is_empty())
            })
            && birthday_month.is_none_or(|month| {
                contact
                    .dates
                    .iter()
                    .any(|(label, date)| is_birthday(label) && date.month() == month)
            })
    }

    fn matches_texts(&self, contact: &Contact) -> bool {
        let Filters {
            met,
            tag,
            relationship,
            employer,
            city,
            has_custom,
            ..
        } = &self.filters;
        let equals = |wanted: &[String], text: &str| wanted.contains(&key(text));
        let contains = |wanted: &[String], text: &str| {
            let text = fold(text);
            wanted.iter().any(|part| text.contains(part))
        };
        (met.is_empty() || contact.met.as_ref().is_some_and(|place| equals(met, place)))
            && (tag.is_empty() || contact.tags.iter().any(|label| equals(tag, label)))
            && (relationship.is_empty()
                || contact
                    .relationships
                    .iter()
                    .any(|link| equals(relationship, &link.kind)))
            && (employer.is_empty()
                || contact
                    .employer
                    .as_ref()
                    .is_some_and(|name| contains(employer, name)))
            && (city.is_empty() || cities(contact).any(|name| contains(city, name)))
            && (has_custom.is_empty()
                || contact.custom.keys().any(|label| equals(has_custom, label)))
    }

    fn matches_words(&self, contact: &Contact) -> bool {
        if self.words.is_empty() {
            return true;
        }
        let text = fold(&search_text(contact));
        self.words.iter().all(|word| text.contains(word))
    }
}

fn cities(contact: &Contact) -> impl Iterator<Item = &String> {
    contact
        .custom
        .iter()
        .filter(|(label, _)| key(label) == "city")
        .map(|(_, value)| value)
}

/// Everything that a search looks at. Contents of files are not part of it.
pub(crate) fn search_text(contact: &Contact) -> String {
    let mut lines: Vec<String> = vec![contact.name.clone()];
    lines.extend(
        [
            &contact.work,
            &contact.employer,
            &contact.met,
            &contact.notes,
        ]
        .into_iter()
        .flatten()
        .cloned(),
    );
    for (label, date) in &contact.dates {
        lines.extend([label.clone(), date.to_string()]);
    }
    for (label, value) in &contact.custom {
        lines.extend([label.clone(), value.clone()]);
    }
    for list in [
        &contact.numbers,
        &contact.profiles,
        &contact.likes,
        &contact.dislikes,
        &contact.tags,
    ] {
        lines.extend(list.iter().cloned());
    }
    lines.extend(contact.numbers.iter().map(|number| digits(number)));
    for link in &contact.relationships {
        lines.push(link.kind.clone());
        lines.extend(link.name.clone());
    }
    lines.extend(contact.stored().map(|file| file.name.clone()));
    lines.join("\n")
}

/// A value that a filter can take, with the number of contacts that have it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Facet {
    pub value: String,
    pub count: usize,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Facets {
    pub met: Vec<Facet>,
    pub tag: Vec<Facet>,
    pub relationship: Vec<Facet>,
    pub employer: Vec<Facet>,
    pub city: Vec<Facet>,
    pub has_custom: Vec<Facet>,
}

/// Counts the values that each text filter can take, most used first.
pub fn facets<'a>(contacts: impl Iterator<Item = &'a Contact> + Clone) -> Facets {
    fn count<'a>(contacts: impl Iterator<Item = Vec<&'a String>>) -> Vec<Facet> {
        let mut found: HashMap<String, Facet> = HashMap::new();
        for texts in contacts {
            // A contact counts once per value, under the first spelling seen.
            let mut seen = HashSet::new();
            for text in texts {
                let folded = key(text);
                if folded.is_empty() || !seen.insert(folded.clone()) {
                    continue;
                }
                let facet = found.entry(folded).or_insert_with(|| Facet {
                    value: text.trim().to_owned(),
                    count: 0,
                });
                facet.count += 1;
            }
        }
        let mut facets: Vec<Facet> = found.into_values().collect();
        facets.sort_by_cached_key(|facet| (std::cmp::Reverse(facet.count), fold(&facet.value)));
        facets
    }

    Facets {
        met: count(contacts.clone().map(|contact| contact.met.iter().collect())),
        tag: count(
            contacts
                .clone()
                .map(|contact| contact.tags.iter().collect()),
        ),
        relationship: count(contacts.clone().map(|contact| {
            contact
                .relationships
                .iter()
                .map(|link| &link.kind)
                .collect()
        })),
        employer: count(
            contacts
                .clone()
                .map(|contact| contact.employer.iter().collect()),
        ),
        city: count(contacts.clone().map(|contact| cities(contact).collect())),
        has_custom: count(contacts.map(|contact| contact.custom.keys().collect())),
    }
}
