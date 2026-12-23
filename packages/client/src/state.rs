use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use rolodex_contracts::ErrorResponse;
use rolodex_domain::{Book, Import};
use rsauth::vault::{Header, Keys};
use serde::Serialize;
use serde::de::DeserializeOwned;
use uuid::Uuid;

use crate::account::Session;
use crate::device::{Answer, Device, Method, Request};
use crate::error::{ClientError, Outcome};
use crate::waiting::Waiting;

/// A device with at most one account. Its methods can overlap, because none of them keeps the
/// state borrowed while it waits.
pub struct Client<D> {
    pub(crate) device: D,
    pub(crate) state: RefCell<State>,
}

#[derive(Default)]
pub(crate) struct State {
    pub session: Option<Session>,
    pub header: Option<Header>,
    pub epoch: i64,
    pub cursor: Option<String>,
    /// The current key, and then those that it replaced. Empty while locked.
    pub keys: Vec<Keys>,
    pub book: Book,
    /// Which edit of each contact the server has.
    pub edits: BTreeMap<Uuid, i64>,
    /// The key that everything on the server had once.
    pub settled: Option<String>,
    /// Changes that the server does not have yet.
    pub waiting: BTreeMap<Uuid, Waiting>,
    /// Files that only this device has so far.
    pub uploads: BTreeSet<Uuid>,
    /// Counts what the book took over, to notice changes.
    pub changes: u64,
    /// Records that did not open here.
    pub unreadable: BTreeSet<Uuid>,
    /// A file that the person looks at before it is imported.
    pub import: Option<Import>,
}

impl State {
    pub fn key(&self) -> Outcome<Keys> {
        self.keys.first().cloned().ok_or(ClientError::Locked)
    }

    pub fn session(&self) -> Outcome<Session> {
        self.session.clone().ok_or(ClientError::SignedOut)
    }

    /// Forgets the key and everything that was opened with it.
    pub fn lock(&mut self) {
        self.keys.clear();
        self.book = Book::default();
        self.edits.clear();
        self.settled = None;
        self.waiting.clear();
        self.uploads.clear();
        self.unreadable.clear();
        self.import = None;
        self.cursor = None;
    }
}

impl<D: Device> Client<D> {
    pub fn new(device: D) -> Self {
        Self {
            device,
            state: RefCell::default(),
        }
    }

    pub fn lock(&self) {
        let mut state = self.state.borrow_mut();
        state.lock();
        if let Some(session) = &mut state.session {
            session.export_key = None;
        }
    }

    /// How many records of the account did not open here.
    pub fn count_unreadable(&self) -> usize {
        self.state.borrow().unreadable.len()
    }

    pub(crate) fn user_id(&self) -> Outcome<Uuid> {
        Ok(self.state.borrow().session()?.user_id)
    }

    /// Gives a success. `signed_in` sends the token of the session.
    pub(crate) async fn request(
        &self,
        method: Method,
        path: &str,
        signed_in: bool,
        kid: Option<String>,
        body: Vec<u8>,
    ) -> Outcome<Answer> {
        let token = match signed_in {
            true => Some(self.state.borrow().session()?.token),
            false => None,
        };
        let answer = self
            .device
            .send(Request {
                method,
                path: path.to_owned(),
                token,
                kid,
                body,
            })
            .await
            .map_err(|_| ClientError::Unreachable)?;
        match answer.status {
            200..=299 => Ok(answer),
            401 if signed_in && !is_reauth(&answer.body) => Err(ClientError::SignedOut),
            // A proxy answers like this while the server behind it restarts.
            502..=504 => Err(ClientError::Unreachable),
            _ => Err(refusal(&answer.body)),
        }
    }

    pub(crate) async fn get<T: DeserializeOwned>(&self, path: &str) -> Outcome<T> {
        let answer = self
            .request(Method::Get, path, true, None, Vec::new())
            .await?;
        read(&answer.body)
    }

    pub(crate) async fn write(
        &self,
        method: Method,
        path: &str,
        body: &impl Serialize,
    ) -> Outcome<Vec<u8>> {
        let answer = self
            .request(method, path, true, None, to_json(body)?)
            .await?;
        Ok(answer.body)
    }
}

fn is_reauth(body: &[u8]) -> bool {
    refusal(body).has_code("REAUTH_REQUIRED")
}

fn refusal(body: &[u8]) -> ClientError {
    match serde_json::from_slice::<ErrorResponse>(body) {
        Ok(ErrorResponse {
            error,
            code: Some(code),
            ..
        }) => ClientError::Refused {
            code,
            reason: error,
        },
        _ => ClientError::NotUnderstood,
    }
}

pub(crate) fn read<T: DeserializeOwned>(body: &[u8]) -> Outcome<T> {
    serde_json::from_slice(body).map_err(|_| ClientError::NotUnderstood)
}

pub(crate) fn to_json(body: &impl Serialize) -> Outcome<Vec<u8>> {
    serde_json::to_vec(body).map_err(|_| ClientError::NotUnderstood)
}
