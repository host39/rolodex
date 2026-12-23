//! `rolodex-client` for the web app. What crosses is JSON text or bytes. A failure is thrown as an
//! `Error` whose `name` is its code and whose `message` is for the person.

mod device;

use jiff::civil::Date;
use rolodex_client::{Client, ClientError, NewKey, Session};
use rolodex_domain::ContactError;
use serde::Serialize;
use serde::de::DeserializeOwned;
use uuid::Uuid;
use wasm_bindgen::prelude::*;

use crate::device::{Browser, Host};

type Answer<T> = Result<T, JsValue>;

fn throw(error: ClientError) -> JsValue {
    let thrown = js_sys::Error::new(&error.to_string());
    thrown.set_name(error.code());
    thrown.into()
}

fn reject(what: &str) -> JsValue {
    throw(ContactError::Invalid(format!("Rolodex Cannot Use This {what}")).into())
}

fn read<T: DeserializeOwned>(what: &str, json: &str) -> Answer<T> {
    serde_json::from_str(json).map_err(|_| reject(what))
}

fn read_id(id: &str) -> Answer<Uuid> {
    id.parse().map_err(|_| throw(ContactError::Missing.into()))
}

fn read_day(day: &str) -> Answer<Date> {
    day.parse().map_err(|_| reject("Date"))
}

fn write(value: Result<impl Serialize, ClientError>) -> Answer<String> {
    let value = value.map_err(throw)?;
    serde_json::to_string(&value).map_err(|_| throw(ClientError::NotUnderstood))
}

#[wasm_bindgen(js_name = createRecoveryKey)]
pub fn create_recovery_key() -> String {
    rolodex_client::create_recovery_key()
}

/// The account of this page. It forgets everything when the page closes.
#[wasm_bindgen]
pub struct Rolodex(Client<Browser>);

/// Accounts and keys.
#[wasm_bindgen]
impl Rolodex {
    #[wasm_bindgen(constructor)]
    pub fn new(host: Host) -> Self {
        Self(Client::new(Browser(host)))
    }

    pub async fn greet(&self) -> Answer<String> {
        write(self.0.greet().await)
    }

    #[wasm_bindgen(js_name = signIn)]
    pub async fn sign_in(&self, username: &str, password: &str) -> Answer<()> {
        let session = self.0.sign_in(username, password).await;
        session.map(drop).map_err(throw)
    }

    #[wasm_bindgen(js_name = forgetEpoch)]
    pub async fn forget_epoch(&self, username: &str) -> Answer<()> {
        self.0.forget_epoch(username).await.map_err(throw)
    }

    #[wasm_bindgen(js_name = signUp)]
    pub async fn sign_up(
        &self,
        username: &str,
        password: &str,
        setup_token: Option<String>,
    ) -> Answer<()> {
        let token = setup_token.as_deref();
        let session = self.0.sign_up(username, password, token).await;
        session.map(drop).map_err(throw)
    }

    pub async fn enroll(&self, enrollment: &str, password: &str) -> Answer<()> {
        self.0.enroll(enrollment, password).await.map_err(throw)
    }

    #[wasm_bindgen(js_name = changePassword)]
    pub async fn change_password(&self, current: &str, new: &str) -> Answer<()> {
        self.0.change_password(current, new).await.map_err(throw)
    }

    /// What `resume` needs after a reload. It opens nothing without a way to unlock.
    pub fn session(&self) -> Option<String> {
        let session = self.0.session()?;
        serde_json::to_string(&session).ok()
    }

    pub fn resume(&self, session: &str) -> Answer<()> {
        let session: Session = read("Session", session)?;
        self.0.resume(session);
        Ok(())
    }

    #[wasm_bindgen(js_name = signOut)]
    pub async fn sign_out(&self) -> Answer<()> {
        self.0.sign_out().await.map_err(throw)
    }

    /// `"new"`, `"locked"` or `"unlocked"`, after unlocking with the password of a sign-in that
    /// just happened.
    pub async fn open(&self) -> Answer<String> {
        write(self.0.unlock_with_session().await)
    }

    #[wasm_bindgen(js_name = createKey)]
    pub async fn create_key(
        &self,
        recovery_key: &str,
        with_password: bool,
        password: Option<String>,
    ) -> Answer<()> {
        let created = self
            .0
            .create_key(recovery_key, with_password, password.as_deref());
        created.await.map_err(throw)
    }

    /// `secret` is `{ kind, secret }`.
    pub async fn unlock(&self, secret: &str) -> Answer<()> {
        let secret = read("Secret", secret)?;
        self.0.unlock(&secret).await.map_err(throw)
    }

    pub fn lock(&self) {
        self.0.lock();
    }

    /// The keys for the secret store of the system. Everything can be read with them.
    #[wasm_bindgen(js_name = exportKeys)]
    pub fn export_keys(&self) -> Answer<String> {
        self.0.export_keys().map_err(throw)
    }

    /// `"locked"` when the account has another key by now.
    #[wasm_bindgen(js_name = unlockWithKeys)]
    pub async fn unlock_with_keys(&self, keys: &str) -> Answer<String> {
        write(self.0.unlock_with_keys(keys).await)
    }

    pub fn ways(&self) -> Answer<String> {
        write(Ok(self.0.ways()))
    }

    #[wasm_bindgen(js_name = addPassphrase)]
    pub async fn add_passphrase(&self, passphrase: &str) -> Answer<()> {
        self.0.add_passphrase(passphrase).await.map_err(throw)
    }

    #[wasm_bindgen(js_name = addRecoveryKey)]
    pub async fn add_recovery_key(&self, recovery_key: &str) -> Answer<()> {
        self.0.add_recovery_key(recovery_key).await.map_err(throw)
    }

    #[wasm_bindgen(js_name = addPassword)]
    pub async fn add_password(&self, password: &str) -> Answer<()> {
        self.0.add_password(password).await.map_err(throw)
    }

    #[wasm_bindgen(js_name = addSecurityKey)]
    pub async fn add_security_key(&self, key: &SecurityKey, label: &str) -> Answer<()> {
        self.0.add_security_key(&key.0, label).await.map_err(throw)
    }

    #[wasm_bindgen(js_name = removeWay)]
    pub async fn remove_way(&self, id: &str) -> Answer<()> {
        self.0.remove_way(id).await.map_err(throw)
    }

    #[wasm_bindgen(js_name = replaceKey)]
    pub async fn replace_key(&self, password: &str, recovery_key: &str) -> Answer<()> {
        let replaced = self.0.replace_key(password, recovery_key).await;
        replaced.map_err(throw)
    }

    /// What the browser asks the security keys of the account.
    #[wasm_bindgen(js_name = askSecurityKey)]
    pub fn ask_security_key(&self, site: &str) -> Answer<String> {
        self.0.ask_security_key(site).map_err(throw)
    }

    /// What the browser creates a credential with.
    #[wasm_bindgen(js_name = askToCreate)]
    pub fn ask_to_create(&self, key: &SecurityKey) -> Answer<String> {
        self.0.ask_to_create(&key.0).map_err(throw)
    }

    /// Whether something changed.
    pub async fn sync(&self) -> Answer<bool> {
        self.0.sync().await.map_err(throw)
    }

    /// Changes that the server does not have yet.
    pub fn unsent(&self) -> Answer<String> {
        write(self.0.read_unsent())
    }

    /// Ends a conflict with another device.
    pub async fn settle(&self, id: &str, keep_mine: bool) -> Answer<()> {
        self.0.settle(read_id(id)?, keep_mine).await.map_err(throw)
    }

    pub async fn devices(&self) -> Answer<String> {
        write(self.0.list_devices().await)
    }

    #[wasm_bindgen(js_name = endDevice)]
    pub async fn end_device(&self, id: &str) -> Answer<()> {
        self.0.end_device(read_id(id)?).await.map_err(throw)
    }

    pub async fn people(&self) -> Answer<String> {
        write(self.0.list_people().await)
    }

    pub async fn invite(&self, username: &str) -> Answer<String> {
        self.0.invite(username).await.map_err(throw)
    }

    #[wasm_bindgen(js_name = resetPassword)]
    pub async fn reset_password(&self, id: &str) -> Answer<String> {
        self.0.reset_password(read_id(id)?).await.map_err(throw)
    }

    #[wasm_bindgen(js_name = approvePerson)]
    pub async fn approve_person(&self, id: &str) -> Answer<()> {
        self.0.approve_person(read_id(id)?).await.map_err(throw)
    }

    #[wasm_bindgen(js_name = deletePerson)]
    pub async fn delete_person(&self, id: &str) -> Answer<()> {
        self.0.delete_person(read_id(id)?).await.map_err(throw)
    }

    #[wasm_bindgen(js_name = countUnreadable)]
    pub fn count_unreadable(&self) -> usize {
        self.0.count_unreadable()
    }
}

/// Contacts.
#[wasm_bindgen]
impl Rolodex {
    /// What the phone's own contacts should hold, by id.
    #[wasm_bindgen(js_name = callerNames)]
    pub fn caller_names(&self) -> Answer<String> {
        write(self.0.read_caller_names())
    }

    pub fn overview(&self, today: &str) -> Answer<String> {
        write(self.0.read_overview(read_day(today)?))
    }

    pub fn birthdays(&self, today: &str, days: u32) -> Answer<String> {
        write(self.0.read_birthdays(read_day(today)?, days))
    }

    pub fn search(&self, filters: &str, today: &str, days: u32) -> Answer<String> {
        let filters = read("Filter", filters)?;
        write(self.0.search(&filters, read_day(today)?, days))
    }

    /// `view` is `{ name, filters }`.
    #[wasm_bindgen(js_name = saveView)]
    pub async fn save_view(&self, view: &str) -> Answer<()> {
        self.0.save_view(read("View", view)?).await.map_err(throw)
    }

    #[wasm_bindgen(js_name = deleteView)]
    pub async fn delete_view(&self, id: &str) -> Answer<()> {
        self.0.delete_view(read_id(id)?).await.map_err(throw)
    }

    pub fn read(&self, id: &str) -> Answer<String> {
        write(self.0.read_contact(read_id(id)?))
    }

    pub async fn create(&self, fields: &str) -> Answer<String> {
        write(self.0.create_contact(read("Contact", fields)?).await)
    }

    pub async fn update(
        &self,
        id: &str,
        revision: i32,
        changes: &str,
        today: &str,
    ) -> Answer<String> {
        let changes = read("Contact", changes)?;
        let (id, today) = (read_id(id)?, read_day(today)?);
        let updated = self.0.update_contact(id, revision.into(), changes, today);
        write(updated.await)
    }

    pub async fn remove(&self, id: &str, revision: i32) -> Answer<()> {
        let removed = self.0.delete_contact(read_id(id)?, revision.into());
        removed.await.map_err(throw)
    }

    #[wasm_bindgen(js_name = reviewMerge)]
    pub fn review_merge(&self, primary: &str, secondary: &str) -> Answer<String> {
        write(self.0.review_merge(read_id(primary)?, read_id(secondary)?))
    }

    pub async fn merge(
        &self,
        primary: &str,
        primary_revision: i32,
        secondary: &str,
        secondary_revision: i32,
        today: &str,
    ) -> Answer<String> {
        let primary = (read_id(primary)?, primary_revision.into());
        let secondary = (read_id(secondary)?, secondary_revision.into());
        let merged = self.0.merge_contacts(primary, secondary, read_day(today)?);
        write(merged.await)
    }

    /// `shared` is `{ contacts, fields }`, and `question` is `{ tool, arguments }`.
    #[wasm_bindgen(js_name = answerAssistant)]
    pub fn answer_assistant(&self, shared: &str, question: &str, today: &str) -> Answer<String> {
        let (shared, question) = (read("Choice", shared)?, read("Question", question)?);
        write(
            self.0
                .answer_assistant(&shared, &question, read_day(today)?),
        )
    }

    #[wasm_bindgen(js_name = reviewProposal)]
    pub fn review_proposal(&self, text: &str, today: &str) -> Answer<String> {
        write(self.0.review_proposal(text, read_day(today)?))
    }

    #[wasm_bindgen(js_name = applyProposal)]
    pub async fn apply_proposal(&self, text: &str, today: &str) -> Answer<String> {
        write(self.0.apply_proposal(text, read_day(today)?).await)
    }

    #[wasm_bindgen(js_name = previewImport)]
    pub fn preview_import(&self, text: &str) -> Answer<String> {
        write(self.0.preview_import(text))
    }

    /// Imports what was previewed last.
    #[wasm_bindgen(js_name = applyImport)]
    pub async fn apply_import(&self) -> Answer<()> {
        self.0.apply_import().await.map_err(throw)
    }

    /// `selection` is `"all"`, `"archived"` or `{ ids }`.
    #[wasm_bindgen(js_name = exportContacts)]
    pub async fn export_contacts(&self, selection: &str) -> Answer<String> {
        let selection = read("Selection", selection)?;
        self.0.export(&selection).await.map_err(throw)
    }

    #[wasm_bindgen(js_name = savePhoto)]
    pub async fn save_photo(&self, name: &str, mime: &str, content: Vec<u8>) -> Answer<String> {
        write(self.0.save_photo(name, mime, &content).await)
    }

    #[wasm_bindgen(js_name = saveAttachment)]
    pub async fn save_attachment(
        &self,
        name: &str,
        mime: &str,
        content: Vec<u8>,
    ) -> Answer<String> {
        write(self.0.save_attachment(name, mime, &content).await)
    }

    #[wasm_bindgen(js_name = readFile)]
    pub async fn read_file(&self, id: &str) -> Answer<Vec<u8>> {
        self.0.read_file(read_id(id)?).await.map_err(throw)
    }
}

/// A security key on its way to become a way to unlock.
#[wasm_bindgen]
pub struct SecurityKey(NewKey);

#[wasm_bindgen]
impl SecurityKey {
    #[wasm_bindgen(constructor)]
    pub fn new(site: &str) -> Self {
        Self(NewKey::new(site))
    }

    /// Takes the created credential. Returns what the key has to be asked next, if anything.
    #[wasm_bindgen(js_name = readCreated)]
    pub fn read_created(&mut self, credential: &str) -> Answer<Option<String>> {
        self.0.read_created(credential).map_err(throw)
    }

    #[wasm_bindgen(js_name = readAnswer)]
    pub fn read_answer(&mut self, credential: &str) -> Answer<()> {
        self.0.read_answer(credential).map_err(throw)
    }
}
