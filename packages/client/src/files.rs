//! Photos and files. Each is encrypted on its own and only comes to the device when it is opened.

use rolodex_domain::{ContactError, MAX_FILE, PHOTO_TYPES, StoredFile};
use rsauth::vault::{Keys, OsRandom, Random, VaultError};
use uuid::Uuid;

use crate::device::{Device, Method};
use crate::error::{ClientError, Outcome};
use crate::state::Client;
use crate::sync::find_key;

/// Part of every encryption, so that nothing else ever opens as a file.
pub const FILE_LABEL: &str = "rolodex/file/v1";
/// Encrypted files up to this size stay on the device, which is every small copy of a photo.
const KEPT: usize = 256 * 1024;

pub(crate) fn random_id() -> Uuid {
    let mut bytes = [0; 16];
    OsRandom.fill(&mut bytes);
    uuid::Builder::from_random_bytes(bytes).into_uuid()
}

fn seal(keys: &Keys, id: Uuid, content: &[u8]) -> Outcome<Vec<u8>> {
    Ok(keys.seal_file(&mut OsRandom, FILE_LABEL, &id.to_string(), content)?)
}

fn open(keys: &[Keys], id: Uuid, kid: &str, sealed: &[u8]) -> Outcome<Vec<u8>> {
    let key = find_key(keys, kid).ok_or(VaultError::OtherKey)?;
    Ok(key.open_file(FILE_LABEL, &id.to_string(), sealed)?.to_vec())
}

fn check(content: &[u8]) -> Outcome<()> {
    let problem = if content.is_empty() {
        "This File Is Empty"
    } else if content.len() as u64 > MAX_FILE {
        "Choose a File Under 25 MB"
    } else {
        return Ok(());
    };
    Err(ContactError::Invalid(problem.to_owned()).into())
}

impl<D: Device> Client<D> {
    /// Without a connection the file waits here, and goes with the contact that has it.
    async fn upload(&self, keys: &Keys, id: Uuid, content: &[u8]) -> Outcome<()> {
        let sealed = seal(keys, id, content)?;
        let kid = keys.kid().to_string();
        let user_id = self.user_id()?;
        if sealed.len() <= KEPT {
            self.device.save_file(user_id, id, &kid, &sealed).await?;
        }
        match self.put(id, &kid, sealed.clone()).await {
            Err(ClientError::Unreachable) => {
                self.device.save_file(user_id, id, &kid, &sealed).await?;
                self.state.borrow_mut().uploads.insert(id);
                self.save_meta().await
            }
            result => result,
        }
    }

    async fn put(&self, id: Uuid, kid: &str, sealed: Vec<u8>) -> Outcome<()> {
        let path = format!("/api/v1/files/{id}");
        match self
            .request(Method::Put, &path, true, Some(kid.to_owned()), sealed)
            .await
        {
            Err(error) if error.has_code("ENCRYPTION_KEY_REPLACED") => {
                self.check().await?;
                Err(ClientError::Locked)
            }
            result => result.map(drop),
        }
    }

    /// Sends those of the files that wait here.
    pub(crate) async fn send_files(&self, ids: &[Uuid]) -> Outcome<()> {
        let user_id = self.user_id()?;
        for id in ids {
            let keys = {
                let state = self.state.borrow();
                if !state.uploads.contains(id) {
                    continue;
                }
                state.keys.clone()
            };
            let current = keys.first().ok_or(ClientError::Locked)?;
            let kept = self.device.load_file(user_id, *id).await?;
            // A browser deletes what it keeps when the disk is full.
            let (kid, sealed) = kept.ok_or(ClientError::Vault {
                code: "FILE_LOST",
                reason: "This Device Lost a File Before It Was Sent. Remove It From the Contact."
                    .to_owned(),
            })?;
            let content = open(&keys, *id, &kid, &sealed)?;
            let sealed = seal(current, *id, &content)?;
            let is_large = sealed.len() > KEPT;
            self.put(*id, &current.kid().to_string(), sealed).await?;
            self.state.borrow_mut().uploads.remove(id);
            self.save_meta().await?;
            if is_large {
                self.device.remove_files(user_id, &[*id]).await?;
            }
        }
        Ok(())
    }

    /// Deletes the copies that this device has of files.
    pub(crate) async fn drop_files(&self, ids: &[Uuid]) -> Outcome<()> {
        if ids.is_empty() {
            return Ok(());
        }
        let before = self.state.borrow().uploads.len();
        self.state
            .borrow_mut()
            .uploads
            .retain(|id| !ids.contains(id));
        if self.state.borrow().uploads.len() != before {
            self.save_meta().await?;
        }
        Ok(self.device.remove_files(self.user_id()?, ids).await?)
    }

    /// Deletes files that were added without a connection and never saved with a contact.
    pub(crate) async fn drop_unused_uploads(&self) -> Outcome<()> {
        let unused = {
            let state = self.state.borrow();
            state.find_unused(state.uploads.iter().copied())
        };
        self.drop_files(&unused).await
    }

    /// Stores a photo with a small copy for the list. It belongs to a contact once one is saved
    /// with it. Until then, and for a day, the server keeps it.
    pub async fn save_photo(&self, name: &str, mime: &str, content: &[u8]) -> Outcome<StoredFile> {
        if !PHOTO_TYPES.contains(&mime) {
            let reason = "Choose a JPEG, PNG or WebP Photo".to_owned();
            return Err(ContactError::Invalid(reason).into());
        }
        let mut file = self.save_attachment(name, mime, content).await?;
        file.preview = self.save_preview(mime, content).await?;
        Ok(file)
    }

    pub(crate) async fn save_preview(&self, mime: &str, photo: &[u8]) -> Outcome<Option<Uuid>> {
        let Some(small) = self.device.shrink(mime, photo).await else {
            return Ok(None);
        };
        let keys = self.state.borrow().key()?;
        let id = random_id();
        self.upload(&keys, id, &small).await?;
        Ok(Some(id))
    }

    pub async fn save_attachment(
        &self,
        name: &str,
        mime: &str,
        content: &[u8],
    ) -> Outcome<StoredFile> {
        let id = random_id();
        self.upload_as(id, content).await?;
        Ok(StoredFile {
            id,
            name: name.to_owned(),
            mime: mime.to_owned(),
            size: content.len() as u64,
            preview: None,
        })
    }

    pub(crate) async fn upload_as(&self, id: Uuid, content: &[u8]) -> Outcome<()> {
        check(content)?;
        let keys = self.state.borrow().key()?;
        self.upload(&keys, id, content).await
    }

    /// The content of a photo or a file, readable.
    pub async fn read_file(&self, id: Uuid) -> Outcome<Vec<u8>> {
        let user_id = self.user_id()?;
        let keys = self.state.borrow().keys.clone();
        if keys.is_empty() {
            return Err(ClientError::Locked);
        }
        if let Some((kid, sealed)) = self.device.load_file(user_id, id).await?
            && let Ok(content) = open(&keys, id, &kid, &sealed)
        {
            return Ok(content);
        }
        let (kid, sealed) = self.download(id).await?;
        let keys = self.state.borrow().trusted().to_vec();
        let content = open(&keys, id, &kid, &sealed)?;
        if sealed.len() <= KEPT {
            self.device.save_file(user_id, id, &kid, &sealed).await?;
        }
        Ok(content)
    }

    pub(crate) async fn is_stored(&self, id: Uuid) -> Outcome<bool> {
        match self.download(id).await {
            Err(error) if error.has_code("ENTITY_NOT_FOUND") => Ok(false),
            result => result.map(|_| true),
        }
    }

    pub(crate) async fn is_kept(&self, id: Uuid) -> Outcome<bool> {
        let kept = self.device.load_file(self.user_id()?, id).await?;
        Ok(kept.is_some())
    }

    async fn download(&self, id: Uuid) -> Outcome<(String, Vec<u8>)> {
        let path = format!("/api/v1/files/{id}");
        let answer = self
            .request(Method::Get, &path, true, None, Vec::new())
            .await?;
        let kid = answer.kid.ok_or(ClientError::NotUnderstood)?;
        Ok((kid, answer.body))
    }

    pub(crate) async fn renew_file(&self, keys: &[Keys], id: Uuid) -> Outcome<()> {
        let current = keys.first().ok_or(ClientError::Locked)?;
        let (kid, sealed) = self.download(id).await?;
        let content = open(keys, id, &kid, &sealed)?;
        self.upload(current, id, &content).await
    }
}
