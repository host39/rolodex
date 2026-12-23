use std::collections::{HashMap, HashSet};
use std::fmt;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::de::{Error, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::book::{Book, Item, Write};
use crate::contact::{Contact, Link, MAX_FILE, StoredFile, check_file_name, check_mime};
use crate::error::{ContactError, Outcome, invalid, require};
use crate::interchange::{read_csv, read_vcards};

/// Most contacts of one import, which is stored as a whole.
pub const MAX_CONTACTS: usize = 1000;
/// Largest file to import, in bytes. Photos and files are inside it.
pub const MAX_IMPORT: usize = 256 * 1024 * 1024;
const MAX_TEXT: usize = 2 * 1024 * 1024;

const PARTIAL: &str =
    "Only the Fields That Rolodex Knows Are Imported. Keep the Original File for the Rest.";
const SYNC_OFF: &str = "Phone Sync Is Off for Imported Contacts.";

/// Which contacts to export.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Selection {
    All,
    Archived,
    Ids(Vec<Uuid>),
}

/// The chosen contacts. A link that leaves the file keeps only the name.
pub fn select(book: &Book, selection: &Selection) -> Outcome<Vec<(Uuid, Contact)>> {
    let chosen: HashSet<Uuid> = match selection {
        Selection::All => book.contacts().map(|(id, _)| id).collect(),
        Selection::Archived => book
            .contacts()
            .filter(|(_, entry)| entry.contact.archived)
            .map(|(id, _)| id)
            .collect(),
        Selection::Ids(ids) => ids.iter().copied().collect(),
    };
    require(!chosen.is_empty(), "Choose at Least One Contact")?;
    let mut contacts = Vec::with_capacity(chosen.len());
    for id in &chosen {
        let mut contact = book.get(*id)?.contact.clone();
        contact.relationships = contact
            .relationships
            .into_iter()
            .filter_map(|link| match link.id {
                Some(target) if !chosen.contains(&target) => {
                    let name = &book.get(target).ok()?.contact.name;
                    Some(Link::named(link.kind, name))
                }
                _ => Some(link),
            })
            .collect();
        contacts.push((*id, contact));
    }
    contacts.sort_unstable_by_key(|(id, _)| *id);
    Ok(contacts)
}

/// A photo or a file inside an export.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct EmbeddedFile {
    name: String,
    mime: String,
    /// Base64.
    data: String,
}

/// One entry of the list of contacts in an export, **readable by everyone**, with the contents of
/// its files.
pub fn export_contact(
    id: Uuid,
    contact: &Contact,
    contents: &HashMap<Uuid, Vec<u8>>,
) -> Outcome<String> {
    let embed = |files: &[StoredFile]| -> Outcome<Value> {
        files
            .iter()
            .map(|file| {
                let content = contents
                    .get(&file.id)
                    .ok_or_else(|| invalid(format!("The File {} Is Missing", file.name)))?;
                to_value(&EmbeddedFile {
                    name: file.name.clone(),
                    mime: file.mime.clone(),
                    data: BASE64_STANDARD.encode(content),
                })
            })
            .collect()
    };
    let mut entry = Map::from_iter([("id".to_owned(), Value::String(id.to_string()))]);
    let Value::Object(fields) = to_value(contact)? else {
        return Err(invalid("This Contact Cannot Be Exported"));
    };
    entry.extend(fields);
    for (key, files) in [
        ("photos", &contact.photos),
        ("attachments", &contact.attachments),
    ] {
        if !files.is_empty() {
            entry.insert(key.to_owned(), embed(files)?);
        }
    }
    Ok(Value::Object(entry).to_string())
}

fn to_value(value: &impl Serialize) -> Outcome<Value> {
    serde_json::to_value(value).map_err(|_| invalid("This Contact Cannot Be Exported"))
}

/// A file that was read, checked and not stored yet.
#[derive(Clone, Debug)]
pub struct Import {
    preview: Preview,
    contacts: Vec<(Uuid, Contact)>,
    files: Vec<ImportedFile>,
}

/// What the person confirms.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Preview {
    pub format: &'static str,
    pub count: usize,
    pub names: Vec<String>,
    pub warnings: Vec<&'static str>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportedFile {
    pub id: Uuid,
    pub mime: String,
    pub is_photo: bool,
    pub content: Vec<u8>,
}

impl Import {
    pub fn preview(&self) -> &Preview {
        &self.preview
    }

    /// Hands over the files, which have to be stored before the contacts.
    pub fn take_files(&mut self) -> Vec<ImportedFile> {
        std::mem::take(&mut self.files)
    }

    /// New contacts to store together. `previews` has the small copies of the photos.
    pub fn into_writes(self, previews: &HashMap<Uuid, Uuid>) -> Vec<Write> {
        self.contacts
            .into_iter()
            .map(|(id, mut contact)| {
                for photo in &mut contact.photos {
                    photo.preview = previews.get(&photo.id).copied();
                }
                Write {
                    id,
                    revision: 0,
                    item: Some(Item::Contact(contact)),
                }
            })
            .collect()
    }
}

/// Reads JSON from an export, CSV or vCard, and checks all of it. Every contact gets a new id, so
/// importing never changes one that exists.
pub fn parse_import(text: &str, new_id: &mut dyn FnMut() -> Uuid) -> Outcome<Import> {
    require(text.len() <= MAX_IMPORT, "Choose a File of Up to 256 MB")?;
    let text = text.trim_start_matches('\u{FEFF}').trim();
    let mut files = Vec::new();
    let (format, rows, mut warnings) = if text.starts_with('{') {
        ("JSON", read_json(text, &mut files, new_id)?, Vec::new())
    } else {
        require(
            text.len() <= MAX_TEXT,
            "CSV and vCard Files Can Have Up to 2 MB",
        )?;
        let is_card = text
            .get(..11)
            .is_some_and(|start| start.eq_ignore_ascii_case("BEGIN:VCARD"));
        let (format, contacts) = if is_card {
            ("vCard", read_vcards(text)?)
        } else {
            ("CSV", read_csv(text)?)
        };
        let rows = contacts.into_iter().map(|contact| (None, contact));
        (format, rows.collect(), vec![PARTIAL])
    };
    require(!rows.is_empty(), "This File Has No Contacts")?;
    require(
        rows.len() <= MAX_CONTACTS,
        "A File Can Have Up to 1,000 Contacts",
    )?;

    let mut replaced = HashMap::new();
    let mut contacts = Vec::with_capacity(rows.len());
    for (old, mut contact) in rows {
        let id = new_id();
        if let Some(old) = old {
            require(
                replaced.insert(old, id).is_none(),
                "This File Has Two Contacts With the Same Id",
            )?;
        }
        if std::mem::take(&mut contact.phone_sync) && !warnings.contains(&SYNC_OFF) {
            warnings.push(SYNC_OFF);
        }
        contacts.push((id, contact));
    }
    for (id, contact) in &mut contacts {
        for target in contact
            .relationships
            .iter_mut()
            .filter_map(|link| link.id.as_mut())
        {
            *target = *replaced
                .get(target)
                .filter(|other| *other != id)
                .ok_or_else(|| invalid("A Related Contact Is Missing From This File"))?;
        }
        contact.validate()?;
    }
    Ok(Import {
        preview: Preview {
            format,
            count: contacts.len(),
            names: contacts
                .iter()
                .map(|(_, contact)| contact.name.clone())
                .collect(),
            warnings,
        },
        contacts,
        files,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    contacts: Vec<Strict>,
}

fn read_json(
    text: &str,
    files: &mut Vec<ImportedFile>,
    new_id: &mut dyn FnMut() -> Uuid,
) -> Outcome<Vec<(Option<Uuid>, Contact)>> {
    let failure = |error: serde_json::Error| -> ContactError {
        invalid(format!("This File Cannot Be Read: {error}"))
    };
    let document: Document = serde_json::from_str(text).map_err(failure)?;
    let mut rows = Vec::with_capacity(document.contacts.len());
    for Strict(row) in document.contacts {
        let Value::Object(mut row) = row else {
            return Err(invalid("This File Has an Entry That Is Not a Contact"));
        };
        let id = row
            .remove("id")
            .map(serde_json::from_value)
            .transpose()
            .map_err(failure)?;
        for (key, is_photo) in [("photos", true), ("attachments", false)] {
            let Some(embedded) = row.remove(key) else {
                continue;
            };
            let embedded: Vec<EmbeddedFile> = serde_json::from_value(embedded).map_err(failure)?;
            let stored: Vec<StoredFile> = embedded
                .into_iter()
                .map(|file| unpack(file, is_photo, files, new_id()))
                .collect::<Outcome<_>>()?;
            row.insert(key.to_owned(), to_value(&stored)?);
        }
        rows.push((
            id,
            serde_json::from_value(Value::Object(row)).map_err(failure)?,
        ));
    }
    Ok(rows)
}

fn unpack(
    file: EmbeddedFile,
    is_photo: bool,
    files: &mut Vec<ImportedFile>,
    id: Uuid,
) -> Outcome<StoredFile> {
    let EmbeddedFile { name, mime, data } = file;
    check_file_name(&name)?;
    check_mime(&mime)?;
    let content = BASE64_STANDARD
        .decode(data)
        .map_err(|_| invalid(format!("The File {name} Is Damaged")))?;
    let size = content.len() as u64;
    require(
        (1..=MAX_FILE).contains(&size),
        "A File Can Have Up to 25 MB and Cannot Be Empty",
    )?;
    files.push(ImportedFile {
        id,
        mime: mime.clone(),
        is_photo,
        content,
    });
    Ok(StoredFile {
        id,
        name,
        mime,
        size,
        preview: None,
    })
}

/// JSON in which no object has a field twice.
struct Strict(Value);

impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(StrictVisitor).map(Self)
    }
}

struct StrictVisitor;

impl<'de> Visitor<'de> for StrictVisitor {
    type Value = Value;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("JSON")
    }

    fn visit_unit<E: Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_bool<E: Error>(self, value: bool) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_string<E: Error>(self, value: String) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Value, A::Error> {
        let mut list = Vec::new();
        while let Some(Strict(item)) = items.next_element()? {
            list.push(item);
        }
        Ok(list.into())
    }

    fn visit_map<A: MapAccess<'de>>(self, mut fields: A) -> Result<Value, A::Error> {
        let mut object = Map::new();
        while let Some((key, Strict(value))) = fields.next_entry::<String, _>()? {
            if object.insert(key.clone(), value).is_some() {
                return Err(A::Error::custom(format!("the field {key} is there twice")));
            }
        }
        Ok(object.into())
    }
}
