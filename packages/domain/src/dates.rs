use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;
use uuid::Uuid;

use crate::book::Book;
use crate::contact::Contact;
use crate::error::{Outcome, require};
use crate::text::fold;

/// Longest view into the future, in days.
pub const MAX_WINDOW: u32 = 366;

/// A date of a contact that is coming up.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Occurrence {
    pub label: String,
    pub date: Date,
    /// Since the stored date. Zero for one that happens once.
    pub years: i16,
}

pub(crate) fn is_birthday(label: &str) -> bool {
    fold(label).contains("birthday")
}

fn is_yearly(label: &str) -> bool {
    is_birthday(label) || fold(label).contains("anniversary")
}

/// The next time that a yearly date falls on or after `today`. February 29 is February 28 in
/// ordinary years.
fn next_time(date: Date, today: Date) -> Option<Date> {
    if date >= today {
        return Some(date);
    }
    let passed = (date.month(), date.day()) < (today.month(), today.day());
    let year = today.year().checked_add(i16::from(passed))?;
    let month = Date::new(year, date.month(), 1).ok()?;
    Date::new(year, date.month(), date.day().min(month.days_in_month())).ok()
}

/// A birthday that is near.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Birthday {
    pub id: Uuid,
    pub name: String,
    pub date: Date,
}

/// The birthdays of active contacts from `today` until `days` later, soonest first. `days` can be
/// zero.
pub fn birthdays(book: &Book, today: Date, days: u32) -> Vec<Birthday> {
    let last = today.saturating_add(i64::from(days.min(MAX_WINDOW)).days());
    let mut found: Vec<Birthday> = book
        .active()
        .filter_map(|(id, entry)| {
            let dates = entry.contact.dates.iter();
            let date = dates
                // One in the future is a mistake.
                .filter(|(label, stored)| is_birthday(label) && **stored < today)
                .filter_map(|(_, stored)| next_time(*stored, today))
                .min()?;
            (date <= last).then(|| Birthday {
                id,
                name: entry.contact.name.clone(),
                date,
            })
        })
        .collect();
    found.sort_by_cached_key(|birthday| (birthday.date, fold(&birthday.name)));
    found
}

/// The dates of a contact from `today` until `days` later, soonest first. Birthdays and
/// anniversaries come back every year.
pub fn upcoming_dates(contact: &Contact, today: Date, days: u32) -> Outcome<Vec<Occurrence>> {
    require(
        (1..=MAX_WINDOW).contains(&days),
        "Look Between 1 and 366 Days Ahead",
    )?;
    let last = today.saturating_add(i64::from(days).days());
    let mut found: Vec<Occurrence> = contact
        .dates
        .iter()
        .filter_map(|(label, stored)| {
            let date = if is_yearly(label) {
                next_time(*stored, today)?
            } else {
                *stored
            };
            (today..=last).contains(&date).then(|| Occurrence {
                label: label.clone(),
                date,
                years: date.year() - stored.year(),
            })
        })
        .collect();
    found.sort_by_cached_key(|item| (item.date, fold(&item.label)));
    Ok(found)
}
