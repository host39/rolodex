//! The key of an account and the ways to unlock it. Both and their protocol come from RSAuth.

use rolodex_contracts::DetailsResponse;
use rsauth::vault::{
    self, Changes, Header, Keys, OsRandom, RecoveryKey, RetiredKey, Slot, SlotKind, Standing,
    new_id, new_prf_salt,
    prf::{self, Credential, Setup, Target},
    standing,
};
use serde::{Deserialize, Serialize};

use crate::account::{Session, to_name};
use crate::device::{Device, Meta, Method};
use crate::error::{ClientError, Outcome};
use crate::state::Client;

const VAULT: &str = "/api/auth/vault";
/// Shown by the browser and on the security key.
const NAME: &str = "Rolodex";
/// How often a change of the keys starts again because another device was faster.
const ATTEMPTS: u32 = 3;

/// What this device can do with the contacts of the account.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    /// The account has no key yet, so it cannot store anything.
    New,
    Locked,
    Unlocked,
}

/// What the person unlocks with.
#[derive(Deserialize)]
#[serde(tag = "kind", content = "secret", rename_all = "snake_case")]
pub enum Secret {
    Password(String),
    Passphrase(String),
    RecoveryKey(String),
    /// What the browser answered to [`Client::ask_security_key`].
    SecurityKey(Credential),
}

/// A way to unlock that the account has.
#[derive(Clone, Debug, Serialize)]
pub struct Way {
    pub id: String,
    pub kind: SlotKind,
    pub label: String,
    /// The password was changed since, so that this no longer opens.
    pub stale: bool,
}

impl From<&Slot> for Way {
    fn from(slot: &Slot) -> Self {
        Self {
            id: slot.id.clone(),
            kind: slot.kind,
            label: slot.label.clone(),
            stale: slot.stale,
        }
    }
}

/// A new recovery key, to show and to write down before anything is encrypted.
pub fn create_recovery_key() -> String {
    RecoveryKey::generate(&mut OsRandom).format()
}

fn wrap_recovery_key(keys: &Keys, recovery_key: &str) -> Outcome<Slot> {
    let recovery_key = RecoveryKey::parse(recovery_key)?;
    let id = new_id(&mut OsRandom);
    Ok(keys.recovery(&mut OsRandom, &id, "Recovery Key", &recovery_key)?)
}

fn wrap_passphrase(keys: &Keys, passphrase: &str) -> Outcome<Slot> {
    let id = new_id(&mut OsRandom);
    Ok(keys.passphrase(&mut OsRandom, &id, "Passphrase", passphrase)?)
}

/// `old` is the way that this one replaces.
fn wrap_password(keys: &Keys, old: Option<&Slot>, session: &Session) -> Outcome<Slot> {
    let export_key = session
        .export_key
        .as_deref()
        .ok_or(ClientError::PasswordNeeded)?;
    let id = old.map_or_else(|| new_id(&mut OsRandom), |old| old.id.clone());
    Ok(keys.password(&mut OsRandom, &id, "Password", export_key)?)
}

fn refuse(code: &'static str, reason: &str) -> ClientError {
    ClientError::Vault {
        code,
        reason: reason.to_owned(),
    }
}

/// The key and those that it replaced, one after the other.
fn collect_keys(held: Keys, retired: &[RetiredKey]) -> Vec<Keys> {
    let mut keys = vec![held];
    // Each key replaced at most one other, so this ends.
    while keys.len() <= retired.len() {
        let older = keys
            .last()
            .and_then(|key| retired.iter().find_map(|old| key.open_retired(old).ok()));
        let Some(older) = older else { break };
        keys.push(older);
    }
    keys
}

impl<D: Device> Client<D> {
    /// `None` where the account has no key yet.
    async fn read_vault(&self) -> Outcome<Option<Header>> {
        match self.get::<DetailsResponse<Header>>(VAULT).await {
            Ok(DetailsResponse { data }) => Ok(Some(data)),
            Err(error) if error.has_code("VAULT_MISSING") => Ok(None),
            Err(error) => Err(error),
        }
    }

    async fn read_retired(&self) -> Outcome<Vec<RetiredKey>> {
        #[derive(Deserialize)]
        struct Retired {
            items: Vec<RetiredKey>,
        }
        match self.get::<Retired>("/api/auth/vault/retired").await {
            Ok(Retired { items }) => Ok(items),
            Err(error) if error.has_code("VAULT_MISSING") => Ok(Vec::new()),
            Err(error) => Err(error),
        }
    }

    /// Looks at the keys on the server. Everything that sends something asks this first. Without a
    /// connection, the device goes by what it knows.
    pub async fn check(&self) -> Outcome<Access> {
        let session = self.state.borrow().session()?;
        if self.state.borrow().header.is_none() {
            let meta = self.device.load_meta(session.user_id).await?;
            let seen = self.device.load_epoch(&to_name(&session.username)).await?;
            let mut state = self.state.borrow_mut();
            state.epoch = state.epoch.max(seen.unwrap_or_default());
            if let Some(meta) = meta {
                state.epoch = state.epoch.max(meta.epoch);
                state.header = meta.header;
            }
        }
        let header = match self.read_vault().await {
            Err(ClientError::Unreachable) if self.state.borrow().header.is_some() => {
                return Ok(match self.state.borrow().keys.is_empty() {
                    true => Access::Locked,
                    false => Access::Unlocked,
                });
            }
            header => header?,
        };
        let held = self.state.borrow().keys.first().cloned();
        let is_known = held
            .as_ref()
            .zip(header.as_ref())
            .is_some_and(|(held, header)| held.kid().to_string() == header.kid);
        let retired = match held.is_some() && !is_known {
            true => self.read_retired().await?,
            false => Vec::new(),
        };
        let mut state = self.state.borrow_mut();
        let standing = standing(held.as_ref(), state.epoch, header.as_ref(), &retired, false)?;
        let access = match standing {
            Standing::Off => Access::New,
            // Whoever has the key can sign its end, but nobody does that with Rolodex.
            Standing::Ended => {
                return Err(refuse(
                    "UNTRUSTED",
                    "The Server Says That the Encryption of This Account Ended. Rolodex Never Ends It.",
                ));
            }
            Standing::Locked => {
                state.lock();
                Access::Locked
            }
            Standing::Unlocked => {
                state.epoch = header.as_ref().map_or(state.epoch, |header| header.epoch);
                Access::Unlocked
            }
        };
        state.header = header;
        Ok(access)
    }

    /// Makes the key of a new account. The person has saved the recovery key before. With
    /// `with_password`, signing in also unlocks.
    pub async fn create_key(
        &self,
        recovery_key: &str,
        with_password: bool,
        password: Option<&str>,
    ) -> Outcome<()> {
        #[derive(Deserialize)]
        struct Next {
            epoch: i64,
        }
        let session = match password {
            Some(password) => self.renew_session(password).await?,
            None => self.state.borrow().session()?,
        };
        let next: DetailsResponse<Next> = self.get("/api/auth/vault/next").await?;
        let epoch = next.data.epoch.max(self.state.borrow().epoch + 1);
        let keys = Keys::generate(&mut OsRandom);
        let mut slots = vec![wrap_recovery_key(&keys, recovery_key)?];
        if with_password {
            slots.push(wrap_password(&keys, None, &session)?);
        }
        let request = keys.create(slots, epoch)?;
        match self.write(Method::Post, VAULT, &request).await {
            Err(error) if error.has_code("REAUTH_REQUIRED") => {
                return Err(ClientError::PasswordNeeded);
            }
            // The answer can get lost, and then the key is there although this failed.
            Err(error) => {
                let stored = self.read_vault().await.ok().flatten();
                if stored.is_none_or(|header| header.kid != keys.kid().to_string()) {
                    return Err(error);
                }
            }
            Ok(_) => {}
        }
        let header = self.read_vault().await?.ok_or(ClientError::NotUnderstood)?;
        self.hold(keys, header).await
    }

    /// Keeps an opened key in memory, and reads the contacts that the device has.
    async fn hold(&self, keys: Keys, header: Header) -> Outcome<()> {
        self.hold_all(vec![keys], header).await
    }

    /// The first key is the current one.
    async fn hold_all(&self, mut known: Vec<Keys>, header: Header) -> Outcome<()> {
        let retired = match self.read_retired().await {
            // Whatever an older key encrypted then opens with the next connection.
            Err(ClientError::Unreachable) => Vec::new(),
            retired => retired?,
        };
        {
            let mut state = self.state.borrow_mut();
            state.epoch = header.epoch;
            state.header = Some(header);
            let mut keys = collect_keys(known.remove(0), &retired);
            for older in known {
                if keys.iter().all(|key| key.kid() != older.kid()) {
                    keys.push(older);
                }
            }
            state.keys = keys;
        }
        self.restore().await
    }

    /// Unlocks with any of the ways that the account has.
    pub async fn unlock(&self, secret: &Secret) -> Outcome<()> {
        // Another device can have changed the keys since this one looked.
        self.check().await?;
        let (header, seen) = {
            let state = self.state.borrow();
            let header = state.header.clone();
            (header.ok_or(ClientError::Locked)?, state.epoch)
        };
        let keys = match secret {
            Secret::Password(password) => {
                let session = self.renew_session(password).await?;
                let export_key = session.export_key.unwrap_or_default();
                let secret = vault::Secret::Password(&export_key);
                open(&header, SlotKind::Password, &secret, seen)?
            }
            Secret::Passphrase(passphrase) => {
                let secret = vault::Secret::Passphrase(passphrase);
                open(&header, SlotKind::Passphrase, &secret, seen)?
            }
            Secret::RecoveryKey(recovery_key) => {
                let recovery_key = RecoveryKey::parse(recovery_key)?;
                let secret = vault::Secret::RecoveryKey(&recovery_key);
                open(&header, SlotKind::RecoveryKey, &secret, seen)?
            }
            Secret::SecurityKey(credential) => prf::open(&header, credential, Some(seen))?.0,
        };
        self.hold(keys, header).await?;
        // Unlocking worked, and a later sign-in repairs this too.
        let _ = self.repair_password_way().await;
        Ok(())
    }

    /// Unlocks right after a sign-in if the password can do that.
    pub async fn unlock_with_session(&self) -> Outcome<Access> {
        let access = self.check().await?;
        if access != Access::Locked {
            return Ok(access);
        }
        let (header, seen, export_key) = {
            let state = self.state.borrow();
            (
                state.header.clone(),
                state.epoch,
                state.session()?.export_key,
            )
        };
        let (Some(header), Some(export_key)) = (header, export_key) else {
            return Ok(access);
        };
        let secret = vault::Secret::Password(&export_key);
        match open(&header, SlotKind::Password, &secret, seen) {
            Ok(keys) => self.hold(keys, header).await.map(|()| Access::Unlocked),
            Err(error) if error.has_code("UNTRUSTED") => Err(error),
            Err(_) => Ok(access),
        }
    }

    /// The keys for the secret store of the system, so that the device opens without a password.
    /// Everything can be read with them.
    pub fn export_keys(&self) -> Outcome<String> {
        let state = self.state.borrow();
        state.key()?;
        let keys: Vec<_> = state.keys.iter().map(Keys::export).collect();
        Ok(keys
            .iter()
            .map(|key| key.as_str())
            .collect::<Vec<_>>()
            .join(" "))
    }

    /// Unlocks with what [`Client::export_keys`] gave. An account whose key was replaced since stays
    /// locked.
    pub async fn unlock_with_keys(&self, exported: &str) -> Outcome<Access> {
        let keys = exported
            .split(' ')
            .map(Keys::import)
            .collect::<Result<Vec<_>, _>>()?;
        self.state.borrow_mut().keys.clone_from(&keys);
        let header = match self.check().await {
            Ok(Access::Unlocked) => self.state.borrow().header.clone(),
            other => {
                self.state.borrow_mut().lock();
                return other;
            }
        };
        self.hold_all(keys, header.ok_or(ClientError::Locked)?)
            .await?;
        Ok(Access::Unlocked)
    }

    pub fn ways(&self) -> Vec<Way> {
        let state = self.state.borrow();
        let slots = state.header.iter().flat_map(|header| &header.slots);
        slots.map(Way::from).collect()
    }

    pub async fn add_passphrase(&self, passphrase: &str) -> Outcome<()> {
        self.change_ways(|changes, keys, _| Ok(changes.insert(wrap_passphrase(keys, passphrase)?)))
            .await
    }

    pub async fn add_recovery_key(&self, recovery_key: &str) -> Outcome<()> {
        self.change_ways(|changes, keys, _| {
            Ok(changes.insert(wrap_recovery_key(keys, recovery_key)?))
        })
        .await
    }

    /// Makes the password unlock, too.
    pub async fn add_password(&self, password: &str) -> Outcome<()> {
        let session = self.renew_session(password).await?;
        self.change_ways(|changes, keys, header| {
            let old = find_password(header);
            let slot = wrap_password(keys, old, &session)?;
            Ok(match old {
                Some(_) => changes.replace(slot),
                None => changes.insert(slot),
            })
        })
        .await
    }

    /// Wraps the key again if the password was changed since it was wrapped.
    pub(crate) async fn repair_password_way(&self) -> Outcome<()> {
        let session = self.state.borrow().session()?;
        if session.export_key.is_none() || self.state.borrow().keys.is_empty() {
            return Ok(());
        }
        self.check().await?;
        let is_stale = {
            let state = self.state.borrow();
            let old = state.header.as_ref().and_then(find_password);
            old.is_some_and(|slot| slot.stale)
        };
        if !is_stale {
            return Ok(());
        }
        self.change_ways(|changes, keys, header| {
            Ok(changes.replace(wrap_password(keys, find_password(header), &session)?))
        })
        .await
    }

    /// Removes a way to unlock, but never the last recovery key. Someone who already has a copy of
    /// the key keeps it until [`Client::replace_key`].
    pub async fn remove_way(&self, id: &str) -> Outcome<()> {
        self.change_ways(|changes, _, header| {
            let stays = |slot: &Slot| slot.id != id && slot.kind == SlotKind::RecoveryKey;
            if !header.slots.iter().any(stays) {
                return Err(refuse(
                    "LAST_RECOVERY_KEY",
                    "Your Contacts Need a Recovery Key. Add Another One First.",
                ));
            }
            Ok(changes.remove(id))
        })
        .await
    }

    async fn change_ways(
        &self,
        change: impl for<'a> Fn(Changes<'a>, &'a Keys, &Header) -> Outcome<Changes<'a>>,
    ) -> Outcome<()> {
        for _ in 0..ATTEMPTS {
            let (header, keys, seen) = self.require_key().await?;
            let changes = change(keys.change(&header, Some(seen)), &keys, &header)?;
            let (request, header) = changes.finish()?;
            match self.write(Method::Patch, VAULT, &request).await {
                Err(error) if error.has_code("VAULT_CONFLICT") => continue,
                result => result?,
            };
            self.expect_epoch(header.epoch).await?;
            self.check().await?;
            return self.save_meta().await;
        }
        Err(refuse(
            "VAULT_CONFLICT",
            "Another Device Is Changing the Keys. Try Again.",
        ))
    }

    /// The server said that it stored a change. One that goes on with the earlier vault is found out
    /// from now on.
    async fn expect_epoch(&self, epoch: i64) -> Outcome<()> {
        self.state.borrow_mut().epoch = epoch;
        self.save_meta().await
    }

    /// The current vault with its key.
    async fn require_key(&self) -> Outcome<(Header, Keys, i64)> {
        if self.check().await? != Access::Unlocked {
            return Err(ClientError::Locked);
        }
        let state = self.state.borrow();
        let header = state.header.clone().ok_or(ClientError::Locked)?;
        Ok((header, state.key()?, state.epoch))
    }

    /// Makes another key, and encrypts everything on the server again with it. The old key and the
    /// old ways to unlock open nothing from then on. If this stops in between, the next sync of any
    /// device goes on.
    pub async fn replace_key(&self, password: &str, recovery_key: &str) -> Outcome<()> {
        let session = self.renew_session(password).await?;
        let (header, old, seen) = self.require_key().await?;
        let keys = Keys::generate(&mut OsRandom);
        let mut slots = vec![wrap_recovery_key(&keys, recovery_key)?];
        if find_password(&header).is_some() {
            slots.push(wrap_password(&keys, None, &session)?);
        }
        let (request, next) = keys.rotate(&mut OsRandom, &old, &header, slots, Some(seen), None)?;
        if let Err(error) = self
            .write(Method::Post, "/api/auth/vault/rotate", &request)
            .await
        {
            let stored = self.read_vault().await.ok().flatten();
            if stored.is_none_or(|header| header.kid != keys.kid().to_string()) {
                return Err(error);
            }
        }
        self.expect_epoch(next.epoch).await?;
        let header = self.read_vault().await?.ok_or(ClientError::NotUnderstood)?;
        keys.check(&header)?;
        self.hold(keys, header).await?;
        self.sync().await.map(drop)
    }

    /// What the browser asks the security keys of the account for. `site` is the domain of the
    /// page.
    pub fn ask_security_key(&self, site: &str) -> Outcome<String> {
        let state = self.state.borrow();
        let header = state.header.as_ref().ok_or(ClientError::Locked)?;
        let targets = Target::slots(site, &header.slots)?;
        let options = prf::request_options(&mut OsRandom, site, &targets)?;
        serde_json::to_string(&options).map_err(|_| ClientError::NotUnderstood)
    }

    /// What the browser creates a credential with, on a key that is no way to unlock yet.
    pub fn ask_to_create(&self, key: &NewKey) -> Outcome<String> {
        let state = self.state.borrow();
        let header = state.header.as_ref().ok_or(ClientError::Locked)?;
        let session = state.session()?;
        let user_id = session.user_id.to_string();
        let options = Setup::new(&key.site, NAME, user_id, session.username)
            .exclude(&header.slots)
            .options(&mut OsRandom, &key.salt)?;
        serde_json::to_string(&options).map_err(|_| ClientError::NotUnderstood)
    }

    pub async fn add_security_key(&self, key: &NewKey, label: &str) -> Outcome<()> {
        self.change_ways(|changes, keys, _| Ok(changes.insert(key.wrap(keys, label)?)))
            .await
    }

    pub(crate) async fn save_meta(&self) -> Outcome<()> {
        let session = self.state.borrow().session()?;
        let meta = self.meta();
        self.device.save(session.user_id, &meta, &[], false).await?;
        if meta.epoch > 0 {
            let name = to_name(&session.username);
            self.device.save_epoch(&name, Some(meta.epoch)).await?;
        }
        Ok(())
    }

    pub(crate) fn meta(&self) -> Meta {
        let state = self.state.borrow();
        Meta {
            cursor: state.cursor.clone(),
            epoch: state.epoch,
            header: state.header.clone(),
            settled: state.settled.clone(),
            uploads: state.uploads.clone(),
        }
    }
}

fn find_password(header: &Header) -> Option<&Slot> {
    header
        .slots
        .iter()
        .find(|slot| slot.kind == SlotKind::Password)
}

/// Tries the secret on every slot of its kind.
fn open(header: &Header, kind: SlotKind, secret: &vault::Secret<'_>, seen: i64) -> Outcome<Keys> {
    let mut failure = refuse(
        "WAY_MISSING",
        "This Account Cannot Be Unlocked Like That. Choose Another Way.",
    );
    for slot in header.slots.iter().filter(|slot| slot.kind == kind) {
        match vault::unlock(header, &slot.id, secret, Some(seen)) {
            Ok(keys) => return Ok(keys),
            Err(error) => failure = error.into(),
        }
    }
    Err(failure)
}

/// A security key on its way to become a way to unlock.
pub struct NewKey {
    site: String,
    salt: Vec<u8>,
    credential_id: Vec<u8>,
    output: Option<Vec<u8>>,
}

impl NewKey {
    /// `site` is the domain of the page.
    pub fn new(site: &str) -> Self {
        Self {
            site: site.to_owned(),
            salt: new_prf_salt(&mut OsRandom).to_vec(),
            credential_id: Vec::new(),
            output: None,
        }
    }

    /// Reads the created credential. Many keys tell their secret only when they are asked again,
    /// with the options that this returns.
    pub fn read_created(&mut self, credential: &str) -> Outcome<Option<String>> {
        let created = parse(credential)?.created()?;
        self.credential_id = created.credential_id;
        self.output = created.output.map(|output| output.bytes().to_vec());
        if self.output.is_some() {
            return Ok(None);
        }
        let target = Target::new(&self.credential_id, &self.salt)?;
        let options = prf::request_options(&mut OsRandom, &self.site, &[target])?;
        serde_json::to_string(&options)
            .map(Some)
            .map_err(|_| ClientError::NotUnderstood)
    }

    pub fn read_answer(&mut self, credential: &str) -> Outcome<()> {
        let answer = parse(credential)?.asserted()?;
        self.output = Some(answer.output.bytes().to_vec());
        Ok(())
    }

    fn wrap(&self, keys: &Keys, label: &str) -> Outcome<Slot> {
        let output = self.output.as_deref().ok_or(ClientError::NotUnderstood)?;
        let target = Target::new(&self.credential_id, &self.salt)?;
        let id = new_id(&mut OsRandom);
        Ok(keys.security_key(&mut OsRandom, &id, label, &target, output, &self.site)?)
    }
}

fn parse(credential: &str) -> Outcome<Credential> {
    serde_json::from_str(credential).map_err(|_| ClientError::NotUnderstood)
}
