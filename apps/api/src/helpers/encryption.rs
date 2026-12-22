//! What the server knows about the encryption of an account: which key is the current one, but
//! never the key itself.

use std::sync::Arc;

use rolodex_core::{BoxError, DomainError, DomainResult};
use rsauth::{RsAuth, VaultService, admit};
use uuid::Uuid;

#[derive(Clone)]
pub struct Encryption {
    vaults: Arc<VaultService>,
}

impl Encryption {
    /// Fails without the key vault, because then every record would be readable or lost.
    pub fn new(auth: &RsAuth) -> Result<Self, BoxError> {
        let vaults = auth.vault().cloned().ok_or("api.encryption.vault-off")?;
        Ok(Self { vaults })
    }

    /// Id of the current key. `None` before the account has one.
    pub async fn find_kid(&self, user_id: Uuid) -> DomainResult<Option<String>> {
        let status =
            self.vaults.status(user_id.into()).await.map_err(|error| {
                DomainError::internal("api.encryption.find-status.failed", error)
            })?;
        Ok(status.map(|status| status.kid.as_str().to_owned()))
    }

    /// Lets an account store only what its current key encrypted, and nothing before it has a key.
    pub async fn admit(
        &self,
        user_id: Uuid,
        kids: impl IntoIterator<Item = &str>,
    ) -> DomainResult<()> {
        let status =
            self.vaults.status(user_id.into()).await.map_err(|error| {
                DomainError::internal("api.encryption.find-status.failed", error)
            })?;
        kids.into_iter()
            .try_for_each(|kid| admit(status.as_ref(), Some(kid)))
            .map_err(|refusal| DomainError::conflict(refusal.to_string(), refusal.code()))
    }
}
