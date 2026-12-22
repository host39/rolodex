use std::str::FromStr;

use indexmap::IndexMap;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;

use crate::error::{ContactError, Outcome, invalid, require};
use crate::text::{check_paragraphs, check_text};

/// Largest photo or file, in bytes.
pub const MAX_FILE: u64 = 25 * 1024 * 1024;
/// Most photos, and most other files, of one contact.
pub const MAX_FILES: usize = 20;
pub const PHOTO_TYPES: [&str; 3] = ["image/jpeg", "image/png", "image/webp"];

const MAX_ENTRIES: usize = 100;
const MAX_LINE: usize = 512;
const MAX_VALUE: usize = 4096;
const MAX_NOTES: usize = 65_536;

/// Everything about a person except the contents of their files, as a client stores it.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Contact {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub employer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub met: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub starred: bool,
    /// Whether the phone's own contacts get this person.
    #[serde(default, skip_serializing_if = "is_false")]
    pub phone_sync: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub archived: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived_on: Option<Date>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub dates: IndexMap<String, Date>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub custom: IndexMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub numbers: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub likes: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dislikes: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub relationships: Vec<Link>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub photos: Vec<StoredFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<StoredFile>,
}

fn is_false(flag: &bool) -> bool {
    !flag
}

/// What another person is to this one. `id` points at a contact, and `name` is somebody without
/// one.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// A photo or a file, whose content is stored apart from the contact.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredFile {
    pub id: Uuid,
    pub name: String,
    pub mime: String,
    /// In bytes, before encryption.
    pub size: u64,
    /// The file with a small copy of a photo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<Uuid>,
}

impl Contact {
    pub fn validate(&self) -> Outcome<()> {
        check_text("The Name", &self.name, MAX_LINE)?;
        for (what, value) in [
            ("The Job Title", &self.work),
            ("The Company", &self.employer),
            ("The Meeting Place", &self.met),
        ] {
            if let Some(value) = value {
                check_text(what, value, MAX_LINE)?;
            }
        }
        if let Some(notes) = &self.notes {
            check_paragraphs("The Notes", notes, MAX_NOTES)?;
        }
        self.validate_groups()?;
        self.validate_lists()?;
        self.relationships.iter().try_for_each(Link::validate)?;
        require(
            self.photos.len() <= MAX_FILES && self.attachments.len() <= MAX_FILES,
            "A Contact Can Have Up to 20 Photos and 20 Files",
        )?;
        self.stored().try_for_each(StoredFile::validate)?;
        require(
            self.photos
                .iter()
                .all(|photo| PHOTO_TYPES.contains(&photo.mime.as_str())),
            "Photos Are JPEG, PNG or WebP Images",
        )
    }

    fn validate_groups(&self) -> Outcome<()> {
        require(
            self.dates.len() <= MAX_ENTRIES && self.custom.len() <= MAX_ENTRIES,
            "A Contact Can Have Up to 100 Dates and 100 Custom Fields",
        )?;
        for label in self.dates.keys() {
            check_text("The Name of a Date", label, MAX_LINE)?;
        }
        for (label, value) in &self.custom {
            check_text("The Name of a Custom Field", label, MAX_LINE)?;
            check_text("A Custom Field", value, MAX_VALUE)?;
        }
        Ok(())
    }

    fn validate_lists(&self) -> Outcome<()> {
        let lists = [
            &self.numbers,
            &self.profiles,
            &self.likes,
            &self.dislikes,
            &self.tags,
        ];
        require(
            lists.iter().all(|list| list.len() <= MAX_ENTRIES)
                && self.relationships.len() <= MAX_ENTRIES,
            "A List of a Contact Can Have Up to 100 Entries",
        )?;
        self.numbers
            .iter()
            .try_for_each(|number| check_number(number))?;
        self.profiles
            .iter()
            .try_for_each(|link| check_profile(link))?;
        for (what, texts) in [
            ("A Like", &self.likes),
            ("A Dislike", &self.dislikes),
            ("A Label", &self.tags),
        ] {
            for text in texts {
                check_text(what, text, MAX_LINE)?;
            }
        }
        Ok(())
    }

    /// Photos and attachments.
    pub fn stored(&self) -> impl Iterator<Item = &StoredFile> {
        self.photos.iter().chain(&self.attachments)
    }

    /// Every file that has to stay on the server for this contact.
    pub fn file_ids(&self) -> Vec<Uuid> {
        let mut ids: Vec<Uuid> = self
            .stored()
            .flat_map(|file| [Some(file.id), file.preview])
            .flatten()
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    pub(crate) fn parse(value: serde_json::Value) -> Outcome<Self> {
        let contact: Self = serde_json::from_value(value).map_err(explain)?;
        contact.validate()?;
        Ok(contact)
    }
}

/// Field names and dates are the only things that a person can get wrong here.
fn explain(error: serde_json::Error) -> ContactError {
    invalid(format!("This Contact Cannot Be Read: {error}"))
}

impl Link {
    pub fn to(kind: impl Into<String>, id: Uuid) -> Self {
        Self {
            kind: kind.into(),
            id: Some(id),
            name: None,
        }
    }

    pub fn named(kind: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            id: None,
            name: Some(name.into()),
        }
    }

    fn validate(&self) -> Outcome<()> {
        check_text("The Kind of a Relationship", &self.kind, MAX_LINE)?;
        match (&self.id, &self.name) {
            (Some(_), None) => Ok(()),
            (None, Some(name)) => check_text("The Name in a Relationship", name, MAX_LINE),
            _ => Err(invalid("A Relationship Needs a Contact or a Name")),
        }
    }
}

impl StoredFile {
    fn validate(&self) -> Outcome<()> {
        check_file_name(&self.name)?;
        check_mime(&self.mime)?;
        require(
            (1..=MAX_FILE).contains(&self.size),
            "A File Can Have Up to 25 MB and Cannot Be Empty",
        )
    }
}

pub(crate) fn check_file_name(name: &str) -> Outcome<()> {
    check_text("The Name of a File", name, 255)?;
    require(
        !matches!(name, "." | "..") && !name.contains(['/', '\\']),
        "The Name of a File Cannot Be a Path",
    )
}

pub(crate) fn check_mime(mime: &str) -> Outcome<()> {
    let is_word = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || "_.+-".contains(character))
    };
    require(
        mime.len() <= 128
            && mime
                .split_once('/')
                .is_some_and(|(group, kind)| is_word(group) && is_word(kind)),
        "The Type of a File Is Not Valid",
    )
}

fn check_number(number: &str) -> Outcome<()> {
    let digits = number.strip_prefix('+').unwrap_or(number);
    require(
        number.len() <= 64
            && digits.bytes().any(|byte| byte.is_ascii_digit())
            && digits
                .bytes()
                .all(|byte| byte.is_ascii_digit() || b"(). -".contains(&byte)),
        "Phone Numbers Have Digits, Spaces, Dots, Dashes and Brackets",
    )
}

fn check_profile(link: &str) -> Outcome<()> {
    let refused = |character: char| character.is_whitespace() || character == '\\';
    let valid = link.len() <= 2048
        && !link.contains(refused)
        && Url::from_str(link).is_ok_and(|url| {
            url.scheme() == "https"
                && url.has_host()
                && url.username().is_empty()
                && url.password().is_none()
        });
    require(valid, "Profile Links Start With https://")?;
    check_text("A Profile Link", link, 2048)
}
