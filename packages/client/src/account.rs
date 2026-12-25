//! Accounts of the server, which come from RSAuth. A password never leaves the device.

use rolodex_contracts::DetailsResponse;
use rsauth::base64url::{decode, encode};
use rsauth::bind_to_server;
use rsauth::opaque::{LoggedIn, Login, Registration};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::device::{Device, Meta, Method};
use crate::error::{ClientError, Outcome};
use crate::state::{Client, State, read, to_json};

/// What the sign-in screen has to know about a server.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Welcome {
    /// Nobody has an account yet. The first one needs the setup token of the server.
    pub needs_setup: bool,
    pub registration: SignUps,
}

/// Who may create an account.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SignUps {
    Off,
    /// An administrator approves each account.
    Pending,
    Open,
}

/// A device that is signed in.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    /// Secret.
    pub token: String,
    pub user_id: Uuid,
    pub username: String,
    /// May manage the accounts of the server.
    pub is_administrator: bool,
    /// Secret, and never stored. It is there after a sign-in, and unlocks an account that its
    /// password unlocks.
    #[serde(skip)]
    pub(crate) export_key: Option<Vec<u8>>,
}

#[derive(Deserialize)]
struct SignedIn {
    token: String,
    user: User,
    /// Names this device at the next sign-in.
    device: Option<String>,
}

#[derive(Deserialize)]
struct User {
    id: Uuid,
    username: String,
    role: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LoginStarted {
    login: String,
    credential_response: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RegisterStarted {
    registration: String,
    registration_response: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChangeStarted {
    change: String,
    credential_response: String,
    registration_response: String,
}

fn message(text: &str) -> Outcome<Vec<u8>> {
    decode(text).ok_or(ClientError::NotUnderstood)
}

impl<D: Device> Client<D> {
    /// Finds out who can sign in.
    pub async fn greet(&self) -> Outcome<Welcome> {
        let answer = self
            .request(Method::Get, "/api/auth/setup", false, None, Vec::new())
            .await?;
        Ok(read::<DetailsResponse<Welcome>>(&answer.body)?.data)
    }

    async fn post<T: DeserializeOwned>(
        &self,
        path: &str,
        signed_in: bool,
        body: &serde_json::Value,
    ) -> Outcome<T> {
        let answer = self
            .request(Method::Post, path, signed_in, None, to_json(body)?)
            .await?;
        // A second step that this app does not have.
        if answer.status == 202 {
            return Err(ClientError::NotUnderstood);
        }
        Ok(read::<DetailsResponse<T>>(&answer.body)?.data)
    }

    /// Proves the password to the server that the requests go to, and to no other one.
    fn bind(&self, proof: &LoggedIn) -> String {
        bind_to_server(&self.device.server(), &encode(&proof.session_key))
    }

    /// Takes a second or more, because the password is stretched on the device.
    pub(crate) async fn prove(&self, username: &str, password: &str) -> Outcome<Session> {
        let (login, request) = Login::start(password)?;
        let name = to_name(username);
        let started: LoginStarted = self
            .post(
                "/api/auth/opaque/login/start",
                false,
                &json!({
                    "username": username,
                    "credentialRequest": encode(&request),
                    "device": self.device.load_token(&name).await?,
                }),
            )
            .await?;
        let proof = login.finish(password, &message(&started.credential_response)?)?;
        let mut signed_in: SignedIn = self
            .post(
                "/api/auth/opaque/login/finish",
                false,
                &json!({
                    "login": started.login,
                    "credentialFinalization": encode(&proof.finalization),
                    "serverProof": self.bind(&proof),
                }),
            )
            .await?;
        let token = signed_in.device.take();
        let session = to_session(username, signed_in, &proof.export_key)?;
        if let Some(token) = token {
            self.device.save_token(&name, &token).await?;
        }
        Ok(session)
    }

    pub async fn sign_in(&self, username: &str, password: &str) -> Outcome<Session> {
        let session = self.prove(username, password).await?;
        Ok(self.enter(session))
    }

    /// Signs in once more, because only the password proves that this is the owner. The new session
    /// takes the place of the old one.
    pub(crate) async fn renew_session(&self, password: &str) -> Outcome<Session> {
        let old = self.state.borrow().session()?;
        let session = self.prove(&old.username, password).await?;
        if session.user_id != old.user_id {
            return Err(ClientError::NotUnderstood);
        }
        // One session too many is no reason to fail.
        let _ = self.end_session().await;
        self.state.borrow_mut().session = Some(session.clone());
        Ok(session)
    }

    /// Creates an account and signs in. Only the first one of a server needs `setup_token`.
    pub async fn sign_up(
        &self,
        username: &str,
        password: &str,
        setup_token: Option<&str>,
    ) -> Outcome<Session> {
        let (registration, request) = Registration::start(password)?;
        let started: RegisterStarted = self
            .post(
                "/api/auth/opaque/register/start",
                false,
                &json!({ "username": username, "registrationRequest": encode(&request) }),
            )
            .await?;
        let registered =
            registration.finish(password, &message(&started.registration_response)?)?;
        let mut body = json!({
            "registration": started.registration,
            "displayName": username,
            "registrationRecord": encode(&registered.upload),
        });
        if let Some(token) = setup_token {
            body["setupToken"] = token.into();
        }
        let signed_in = self
            .post("/api/auth/opaque/register/finish", false, &body)
            .await?;
        let session = to_session(username, signed_in, &registered.export_key)?;
        // An earlier account of this name is gone.
        self.device.save_epoch(&to_name(username), None).await?;
        Ok(self.enter(session))
    }

    /// Sets the password of an account with the enrollment that an administrator handed out, for a
    /// new person or for one who forgot the password. Signing in comes after it.
    pub async fn enroll(&self, enrollment: &str, password: &str) -> Outcome<()> {
        let (registration, request) = Registration::start(password)?;
        let started: RegisterStarted = self
            .post(
                "/api/auth/opaque/enroll/start",
                false,
                &json!({ "enrollment": enrollment, "registrationRequest": encode(&request) }),
            )
            .await?;
        let registered =
            registration.finish(password, &message(&started.registration_response)?)?;
        let body = json!({
            "registration": started.registration,
            "registrationRecord": encode(&registered.upload),
        });
        self.request(
            Method::Post,
            "/api/auth/opaque/enroll/finish",
            false,
            None,
            to_json(&body)?,
        )
        .await
        .map(drop)
    }

    /// Changes the password. Other devices are signed out, and the new password unlocks if the old
    /// one did.
    pub async fn change_password(&self, current: &str, new: &str) -> Outcome<()> {
        let name = to_name(&self.state.borrow().session()?.username);
        let (login, credential) = Login::start(current)?;
        let (registration, request) = Registration::start(new)?;
        let started: ChangeStarted = self
            .post(
                "/api/auth/opaque/password/start",
                true,
                &json!({
                    "credentialRequest": encode(&credential),
                    "registrationRequest": encode(&request),
                    "device": self.device.load_token(&name).await?,
                }),
            )
            .await?;
        let proof = login.finish(current, &message(&started.credential_response)?)?;
        let registered = registration.finish(new, &message(&started.registration_response)?)?;
        let body = json!({
            "change": started.change,
            "credentialFinalization": encode(&proof.finalization),
            "serverProof": self.bind(&proof),
            "registrationRecord": encode(&registered.upload),
        });
        self.write(Method::Post, "/api/auth/opaque/password/finish", &body)
            .await?;
        if let Some(session) = &mut self.state.borrow_mut().session {
            session.export_key = Some(registered.export_key.to_vec());
        }
        self.repair_password_way().await
    }

    /// The session to keep for [`Client::resume`].
    pub fn session(&self) -> Option<Session> {
        self.state.borrow().session.clone()
    }

    /// Goes on with a session that the device kept.
    pub fn resume(&self, session: Session) {
        self.enter(session);
    }

    fn enter(&self, session: Session) -> Session {
        *self.state.borrow_mut() = State {
            session: Some(session.clone()),
            ..State::default()
        };
        session
    }

    /// Believes the server about the key of an account, although this device saw a newer one. For a
    /// person who knows why, for example because the account was made again.
    pub async fn forget_epoch(&self, username: &str) -> Outcome<()> {
        self.device.save_epoch(&to_name(username), None).await?;
        let user_id = {
            let mut state = self.state.borrow_mut();
            state.epoch = 0;
            state.header = None;
            state.session()?.user_id
        };
        if let Some(meta) = self.device.load_meta(user_id).await? {
            let meta = Meta {
                epoch: 0,
                header: None,
                ..meta
            };
            self.device.save(user_id, &meta, &[], false).await?;
        }
        Ok(())
    }

    async fn end_session(&self) -> Outcome<()> {
        self.request(Method::Post, "/api/auth/logout", true, None, Vec::new())
            .await
            .map(drop)
    }

    /// Ends the session and deletes what this device kept of the account.
    pub async fn sign_out(&self) -> Outcome<()> {
        let user_id = self.user_id()?;
        // The session ends on its own if the server does not answer.
        let _ = self.end_session().await;
        *self.state.borrow_mut() = State::default();
        Ok(self.device.forget(user_id).await?)
    }
}

/// Names that only differ in this are the same to the server.
pub(crate) fn to_name(username: &str) -> String {
    username.trim().to_lowercase()
}

/// What a device knows about the key of an account goes by the name that the person typed, so the
/// server cannot answer with another one.
fn to_session(
    username: &str,
    SignedIn { token, user, .. }: SignedIn,
    export_key: &[u8],
) -> Outcome<Session> {
    if to_name(&user.username) != to_name(username) {
        return Err(ClientError::NotUnderstood);
    }
    Ok(Session {
        token,
        user_id: user.id,
        username: user.username,
        is_administrator: user.role == "administrator",
        export_key: Some(export_key.to_vec()),
    })
}
