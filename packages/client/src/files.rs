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
    async fn upload(&self, keys: &Keys, id: Uuid, content: &[u8]) -> Outcome<()> {
        let sealed = seal(keys, id, content)?;
        let kid = keys.kid().to_string();
        if sealed.len() <= KEPT {
            let user_id = self.user_id()?;
            self.device.save_file(user_id, id, &kid, &sealed).await?;
        }
        let path = format!("/api/v1/files/{id}");
        match self
            .request(Method::Put, &path, true, Some(kid), sealed)
            .await
        {
            Err(error) if error.has_code("ENCRYPTION_KEY_REPLACED") => {
                self.check().await?;
                Err(ClientError::Locked)
            }
            result => result.map(drop),
        }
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
        let content = open(&keys, id, &kid, &sealed)?;
        if sealed.len() <= KEPT {
            self.device.save_file(user_id, id, &kid, &sealed).await?;
        }
        Ok(content)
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
