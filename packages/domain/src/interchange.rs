//! Reads the part of CSV and vCard files that contacts have a place for. Links in them are never
//! followed.

use jiff::civil::Date;
use jiff::fmt::strtime;

use crate::contact::Contact;
use crate::error::{ContactError, Outcome, invalid, require};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Field {
    Name,
    First,
    Last,
    Employer,
    Work,
    Phone,
    Email,
    City,
    Birthday,
    Met,
}

fn column(heading: &str) -> Option<Field> {
    let words: Vec<String> = heading
        .to_lowercase()
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect();
    let is_count = |word: &str| word.bytes().all(|byte| byte.is_ascii_digit());
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match words[..] {
        ["phone", count, "value"] if is_count(count) => return Some(Field::Phone),
        ["email", count, "value"] | ["e", "mail", count, "value"] if is_count(count) => {
            return Some(Field::Email);
        }
        _ => {}
    }
    Some(match words.join(" ").as_str() {
        "name" | "full name" | "display name" => Field::Name,
        "first name" | "given name" => Field::First,
        "last name" | "family name" => Field::Last,
        "organization" | "company" | "employer" | "organization name" | "organization 1 name" => {
            Field::Employer
        }
        "work" | "job title" | "title" | "organization title" | "organization 1 title" => {
            Field::Work
        }
        "phone" | "phone number" | "mobile phone" | "mobile" | "home phone" | "business phone"
        | "work phone" => Field::Phone,
        "email" | "e mail" | "email address" | "e mail address" => Field::Email,
        "city" | "home city" | "work city" => Field::City,
        "birthday" => Field::Birthday,
        "where met" | "met" => Field::Met,
        _ => return None,
    })
}

fn birthday(value: &str) -> Outcome<Date> {
    let compact = value.len() == 8 && value.bytes().all(|byte| byte.is_ascii_digit());
    let format = if compact { "%Y%m%d" } else { "%Y-%m-%d" };
    strtime::parse(format, value)
        .and_then(|parsed| parsed.to_date())
        .map_err(|_| invalid("Birthdays Need a Full Date Such as 1990-01-31"))
}

/// Keeps every phone number, and the first value of everything else.
fn collect(fields: Vec<(Field, String)>) -> Outcome<Contact> {
    let mut contact = Contact::default();
    let (mut first, mut last) = (String::new(), String::new());
    let keep = |place: &mut String, value: String| {
        if place.is_empty() {
            *place = value;
        }
    };
    for (field, value) in fields {
        let value = value.trim().to_owned();
        if value.is_empty() {
            continue;
        }
        match field {
            Field::Name => keep(&mut contact.name, value),
            Field::First => keep(&mut first, value),
            Field::Last => keep(&mut last, value),
            Field::Employer => {
                contact.employer.get_or_insert(value);
            }
            Field::Work => {
                contact.work.get_or_insert(value);
            }
            Field::Met => {
                contact.met.get_or_insert(value);
            }
            Field::Phone => {
                let number = match value.split_at_checked(4) {
                    Some((scheme, number)) if scheme.eq_ignore_ascii_case("tel:") => {
                        number.to_owned()
                    }
                    _ => value,
                };
                if !contact.numbers.contains(&number) {
                    contact.numbers.push(number);
                }
            }
            Field::Email => {
                contact.custom.entry("Email".to_owned()).or_insert(value);
            }
            Field::City => {
                contact.custom.entry("City".to_owned()).or_insert(value);
            }
            Field::Birthday => {
                let date = birthday(&value)?;
                contact.dates.entry("Birthday".to_owned()).or_insert(date);
            }
        }
    }
    if contact.name.is_empty() {
        contact.name = format!("{first} {last}").trim().to_owned();
    }
    Ok(contact)
}

pub(crate) fn read_csv(text: &str) -> Outcome<Vec<Contact>> {
    let failure = |_| -> ContactError { invalid("This CSV File Is Damaged") };
    let quotes = text.bytes().filter(|byte| *byte == b'"').count();
    require(quotes % 2 == 0, "This CSV File Is Damaged")?;
    let mut reader = csv::Reader::from_reader(text.as_bytes());
    let headings = reader.headers().map_err(failure)?;
    require(
        headings.len() <= 100,
        "A CSV File Can Have Up to 100 Columns",
    )?;
    let columns: Vec<Option<Field>> = headings.iter().map(column).collect();
    require(
        columns
            .iter()
            .any(|field| matches!(field, Some(Field::Name | Field::First | Field::Last))),
        "The CSV File Needs a Column With Names",
    )?;
    reader
        .records()
        .map(|row| {
            let row = row.map_err(failure)?;
            let fields = columns
                .iter()
                .zip(&row)
                .filter_map(|(field, value)| field.map(|field| (field, value.to_owned())));
            collect(fields.collect())
        })
        .collect()
}

/// The version and the fields of a card that did not end yet.
type OpenCard<'a> = (Option<&'a str>, Vec<(Field, String)>);

pub(crate) fn read_vcards(text: &str) -> Outcome<Vec<Contact>> {
    // A line that starts with a space goes on with the one before.
    let unfolded = text
        .replace("\r\n", "\n")
        .replace("\n ", "")
        .replace("\n\t", "");
    let mut contacts = Vec::new();
    let mut card: Option<OpenCard> = None;
    for line in unfolded.lines().filter(|line| !line.is_empty()) {
        if line.eq_ignore_ascii_case("BEGIN:VCARD") {
            require(card.is_none(), "This vCard File Is Damaged")?;
            card = Some((None, Vec::new()));
            continue;
        }
        let (version, fields) = card
            .as_mut()
            .ok_or_else(|| invalid("This vCard File Is Damaged"))?;
        if line.eq_ignore_ascii_case("END:VCARD") {
            require(
                matches!(version, Some("3.0" | "4.0")),
                "Only vCard 3.0 and 4.0 Can Be Read",
            )?;
            contacts.push(collect(std::mem::take(fields))?);
            card = None;
            continue;
        }
        let (header, value) = line
            .split_once(':')
            .ok_or_else(|| invalid("This vCard File Is Damaged"))?;
        let name = header.split(';').next().unwrap_or_default();
        let name = name.rsplit('.').next().unwrap_or_default().to_uppercase();
        let field = match name.as_str() {
            "VERSION" => {
                require(version.is_none(), "This vCard File Is Damaged")?;
                *version = Some(value);
                continue;
            }
            "FN" => Field::Name,
            "ORG" => Field::Employer,
            "TITLE" => Field::Work,
            "TEL" => Field::Phone,
            "EMAIL" => Field::Email,
            "BDAY" => Field::Birthday,
            _ => continue,
        };
        require(
            !header.to_uppercase().contains("ENCODING="),
            "vCard Fields With an Encoding Cannot Be Read",
        )?;
        fields.push((field, unescape(value, field == Field::Employer)));
    }
    require(card.is_none(), "This vCard File Is Damaged")?;
    Ok(contacts)
}

/// `first` stops at the first part of a value that has several.
fn unescape(value: &str, first: bool) -> String {
    let mut text = String::with_capacity(value.len());
    let mut characters = value.chars();
    while let Some(character) = characters.next() {
        match character {
            '\\' => match characters.next() {
                Some('n' | 'N') => text.push(' '),
                Some(escaped) => text.push(escaped),
                None => {}
            },
            ';' if first => break,
            _ => text.push(character),
        }
    }
    text
}
