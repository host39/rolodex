use std::collections::BTreeSet;

use jiff::Timestamp;
use rolodex_contracts::{RecordState, RecordWrite};
use rsauth::vault::Header;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// The device around this crate.
#[expect(
    async_fn_in_trait,
    reason = "a browser runs all of it on one thread, so nothing has to be sent to another"
)]
pub trait Device {
    /// Where [`Device::send`] sends requests to, for example `https://rolodex.example.com`. A
    /// sign-in is made for this address, so it never comes from an answer of the server.
    fn server(&self) -> String;

    /// Sends a request to the server. Any status is an answer. Only a request that got none fails.
    async fn send(&self, request: Request) -> Result<Answer, DeviceError>;

    /// What the device knows of the account, or `None` before the first [`Device::save`].
    async fn load_meta(&self, user_id: Uuid) -> Result<Option<Meta>, DeviceError>;

    /// The highest epoch of the key vault that this device saw for the name that the person signs
    /// in with, also after signing out. The server says which id belongs to a name, so this never
    /// goes by the id.
    async fn load_epoch(&self, username: &str) -> Result<Option<i64>, DeviceError>;

    /// `None` forgets it.
    async fn save_epoch(&self, username: &str, epoch: Option<i64>) -> Result<(), DeviceError>;

    /// The token that [`Device::save_token`] kept last for this server and name.
    async fn load_token(&self, username: &str) -> Result<Option<String>, DeviceError>;

    /// Keeps the token that names this device at the next sign-in, also after signing out.
    /// Strangers who guess the password then lock out themselves, but not this device.
    async fn save_token(&self, username: &str, token: &str) -> Result<(), DeviceError>;

    /// The records that it kept, still encrypted.
    async fn load_records(&self, user_id: Uuid) -> Result<Vec<RecordState>, DeviceError>;

    /// Keeps the changed records. With `anew`, everything that was kept before goes first.
    async fn save(
        &self,
        user_id: Uuid,
        meta: &Meta,
        records: &[RecordState],
        anew: bool,
    ) -> Result<(), DeviceError>;

    /// The time now, by the clock of the device.
    fn now(&self) -> Timestamp;

    /// Changes that the server does not have yet, still encrypted.
    async fn load_waiting(&self, user_id: Uuid) -> Result<Vec<RecordWrite>, DeviceError>;

    /// Keeps changes, each in place of an earlier one of the same contact. Forgets the `settled`.
    async fn save_waiting(
        &self,
        user_id: Uuid,
        writes: &[RecordWrite],
        settled: &[Uuid],
    ) -> Result<(), DeviceError>;

    /// A file that was kept, still encrypted, with the id of its key.
    async fn load_file(
        &self,
        user_id: Uuid,
        id: Uuid,
    ) -> Result<Option<(String, Vec<u8>)>, DeviceError>;

    async fn save_file(
        &self,
        user_id: Uuid,
        id: Uuid,
        kid: &str,
        content: &[u8],
    ) -> Result<(), DeviceError>;

    async fn remove_files(&self, user_id: Uuid, ids: &[Uuid]) -> Result<(), DeviceError>;

    /// Deletes everything that was kept of the account.
    async fn forget(&self, user_id: Uuid) -> Result<(), DeviceError>;

    /// A small JPEG copy of a photo, or `None` for one that the device cannot show.
    async fn shrink(&self, mime: &str, photo: &[u8]) -> Option<Vec<u8>>;
}

#[derive(Clone, Debug, thiserror::Error)]
#[error("{0}")]
pub struct DeviceError(pub String);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

impl Method {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
        }
    }
}

pub struct Request {
    pub method: Method,
    /// Follows the address of the server, for example `/api/v1/records`.
    pub path: String,
    /// For the header `Authorization: Bearer`.
    pub token: Option<String>,
    /// The key that encrypted the file in the body. Without one, the body is JSON.
    pub kid: Option<String>,
    pub body: Vec<u8>,
}

pub struct Answer {
    pub status: u16,
    /// The header with the key of a file.
    pub kid: Option<String>,
    pub body: Vec<u8>,
}

/// What a device keeps next to the encrypted records. Nothing in it is secret.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    /// How far the changes of the account were read.
    pub cursor: Option<String>,
    /// The highest epoch of the key vault that this device saw, so that no server can bring back
    /// an older one.
    pub epoch: i64,
    /// The key that everything on the server had once. From then on, nothing with an earlier key
    /// is believed.
    pub settled: Option<String>,
    /// The locked keys, to unlock without a connection.
    pub header: Option<Header>,
    /// Files that only this device has so far.
    pub uploads: BTreeSet<Uuid>,
}
