use std::collections::HashMap;

use rolodex_domain::{ContactError, Preview, Selection, export_contact, parse_import, select};

use crate::device::Device;
use crate::error::Outcome;
use crate::files::random_id;
use crate::state::Client;

impl<D: Device> Client<D> {
    /// Reads a file, and keeps it until the person confirms it with [`Client::apply_import`].
    pub fn preview_import(&self, text: &str) -> Outcome<Preview> {
        let import = parse_import(text, &mut random_id)?;
        let preview = import.preview().clone();
        self.state.borrow_mut().import = Some(import);
        Ok(preview)
    }

    /// Stores the contacts of the previewed file, all of them or none.
    pub async fn apply_import(&self) -> Outcome<()> {
        let import = self.state.borrow_mut().import.take();
        let nothing = || ContactError::Invalid("Choose the File Again".to_owned());
        let mut import = import.ok_or_else(nothing)?;
        let mut previews = HashMap::new();
        for file in import.take_files() {
            self.upload_as(file.id, &file.content).await?;
            if file.is_photo
                && let Some(preview) = self.save_preview(&file.mime, &file.content).await?
            {
                previews.insert(file.id, preview);
            }
        }
        self.store(import.into_writes(&previews)).await
    }

    /// The chosen contacts with their photos and files as JSON, **readable by everyone**.
    pub async fn export(&self, selection: &Selection) -> Outcome<String> {
        let contacts = {
            let state = self.state.borrow();
            state.key()?;
            select(&state.book, selection)?
        };
        let mut entries = Vec::with_capacity(contacts.len());
        for (id, contact) in contacts {
            let mut contents = HashMap::new();
            for file in contact.stored() {
                contents.insert(file.id, self.read_file(file.id).await?);
            }
            entries.push(export_contact(id, &contact, &contents)?);
        }
        Ok(format!("{{\"contacts\":[{}]}}", entries.join(",")))
    }
}
