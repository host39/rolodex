use jiff::Timestamp;
use rolodex_client::{Answer, Device, DeviceError, Meta, Request};
use rolodex_contracts::{RecordState, RecordWrite};
use serde::Serialize;
use serde::de::DeserializeOwned;
use uuid::Uuid;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const TYPES: &str = r#"
/** The network, the storage and the pictures of the browser. Everything in it is encrypted. */
export interface Host {
  /** The address that `send` sends to, never one that a server told. */
  server(): string;
  /** Only fails when no answer comes. */
  send(
    method: string,
    path: string,
    token: string | undefined,
    kid: string | undefined,
    body: Uint8Array
  ): Promise<{ status: number; kid?: string; body: Uint8Array }>;
  loadMeta(user: string): Promise<string | undefined>;
  /** What was kept for a name at this server. `forget` leaves it. */
  loadEpoch(username: string): Promise<number | undefined>;
  saveEpoch(username: string, epoch: number | undefined): Promise<void>;
  /** Names this device at the next sign-in. Kept like the epoch, also after `forget`. */
  loadToken(username: string): Promise<string | undefined>;
  saveToken(username: string, token: string): Promise<void>;
  /** A JSON list. */
  loadRecords(user: string): Promise<string>;
  /** With `anew`, everything that was kept before goes first. */
  save(user: string, meta: string, records: string, anew: boolean): Promise<void>;
  /** Changes that the server does not have yet, as a JSON list. */
  loadWaiting(user: string): Promise<string>;
  /** Each change takes the place of an earlier one with the same id. The settled ones go. */
  saveWaiting(user: string, writes: string, settled: string[]): Promise<void>;
  loadFile(user: string, id: string): Promise<{ kid: string; content: Uint8Array } | undefined>;
  saveFile(user: string, id: string, kid: string, content: Uint8Array): Promise<void>;
  removeFiles(user: string, ids: string[]): Promise<void>;
  forget(user: string): Promise<void>;
  /** A small JPEG copy, or `undefined` for a photo that the browser cannot show. */
  shrink(mime: string, photo: Uint8Array): Promise<Uint8Array | undefined>;
}
"#;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(typescript_type = "Host")]
    pub type Host;

    #[wasm_bindgen(method)]
    fn server(this: &Host) -> String;
    #[wasm_bindgen(method, catch)]
    async fn send(
        this: &Host,
        method: &str,
        path: &str,
        token: Option<String>,
        kid: Option<String>,
        body: Vec<u8>,
    ) -> Result<HostAnswer, JsValue>;
    #[wasm_bindgen(method, catch, js_name = loadMeta)]
    async fn load_meta(this: &Host, user: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(method, catch, js_name = loadEpoch)]
    async fn load_epoch(this: &Host, username: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(method, catch, js_name = saveEpoch)]
    async fn save_epoch(this: &Host, username: &str, epoch: Option<f64>) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = loadToken)]
    async fn load_token(this: &Host, username: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(method, catch, js_name = saveToken)]
    async fn save_token(this: &Host, username: &str, token: &str) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = loadRecords)]
    async fn load_records(this: &Host, user: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(method, catch)]
    async fn save(
        this: &Host,
        user: &str,
        meta: &str,
        records: &str,
        anew: bool,
    ) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = loadWaiting)]
    async fn load_waiting(this: &Host, user: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(method, catch, js_name = saveWaiting)]
    async fn save_waiting(
        this: &Host,
        user: &str,
        writes: &str,
        settled: Vec<String>,
    ) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = loadFile)]
    async fn load_file(this: &Host, user: &str, id: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(method, catch, js_name = saveFile)]
    async fn save_file(
        this: &Host,
        user: &str,
        id: &str,
        kid: &str,
        content: Vec<u8>,
    ) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = removeFiles)]
    async fn remove_files(this: &Host, user: &str, ids: Vec<String>) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    async fn forget(this: &Host, user: &str) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    async fn shrink(this: &Host, mime: &str, photo: Vec<u8>) -> Result<JsValue, JsValue>;

    type HostAnswer;
    #[wasm_bindgen(method, getter)]
    fn status(this: &HostAnswer) -> u16;
    #[wasm_bindgen(method, getter)]
    fn kid(this: &HostAnswer) -> Option<String>;
    #[wasm_bindgen(method, getter)]
    fn body(this: &HostAnswer) -> Vec<u8>;

    type HostFile;
    #[wasm_bindgen(method, getter)]
    fn kid(this: &HostFile) -> String;
    #[wasm_bindgen(method, getter)]
    fn content(this: &HostFile) -> Vec<u8>;
}

/// The browser around the page.
pub struct Browser(pub Host);

fn fail(error: JsValue) -> DeviceError {
    let reason = error.dyn_ref::<js_sys::Error>().map(js_sys::Error::message);
    DeviceError(reason.map_or_else(|| "Unknown Error".to_owned(), String::from))
}

fn damaged(error: serde_json::Error) -> DeviceError {
    DeviceError(error.to_string())
}

fn to_text(value: &impl Serialize) -> Result<String, DeviceError> {
    serde_json::to_string(value).map_err(damaged)
}

fn read<T: DeserializeOwned>(value: &JsValue) -> Result<Option<T>, DeviceError> {
    let text = value.as_string();
    text.map(|text| serde_json::from_str(&text).map_err(damaged))
        .transpose()
}

impl Device for Browser {
    fn server(&self) -> String {
        self.0.server()
    }

    async fn send(&self, request: Request) -> Result<Answer, DeviceError> {
        let Request {
            method,
            path,
            token,
            kid,
            body,
        } = request;
        let answer = self
            .0
            .send(method.as_str(), &path, token, kid, body)
            .await
            .map_err(fail)?;
        Ok(Answer {
            status: answer.status(),
            kid: answer.kid(),
            body: answer.body(),
        })
    }

    async fn load_meta(&self, user_id: Uuid) -> Result<Option<Meta>, DeviceError> {
        let meta = self.0.load_meta(&user_id.to_string()).await;
        read(&meta.map_err(fail)?)
    }

    async fn load_epoch(&self, username: &str) -> Result<Option<i64>, DeviceError> {
        let epoch = self.0.load_epoch(username).await.map_err(fail)?;
        Ok(epoch.as_f64().map(|epoch| epoch as i64))
    }

    async fn save_epoch(&self, username: &str, epoch: Option<i64>) -> Result<(), DeviceError> {
        let epoch = epoch.map(|epoch| epoch as f64);
        self.0.save_epoch(username, epoch).await.map_err(fail)
    }

    async fn load_token(&self, username: &str) -> Result<Option<String>, DeviceError> {
        let token = self.0.load_token(username).await.map_err(fail)?;
        Ok(token.as_string())
    }

    async fn save_token(&self, username: &str, token: &str) -> Result<(), DeviceError> {
        self.0.save_token(username, token).await.map_err(fail)
    }

    async fn load_records(&self, user_id: Uuid) -> Result<Vec<RecordState>, DeviceError> {
        let records = self.0.load_records(&user_id.to_string()).await;
        Ok(read(&records.map_err(fail)?)?.unwrap_or_default())
    }

    async fn save(
        &self,
        user_id: Uuid,
        meta: &Meta,
        records: &[RecordState],
        anew: bool,
    ) -> Result<(), DeviceError> {
        let (meta, records) = (to_text(meta)?, to_text(&records)?);
        self.0
            .save(&user_id.to_string(), &meta, &records, anew)
            .await
            .map_err(fail)
    }

    fn now(&self) -> Timestamp {
        Timestamp::from_millisecond(js_sys::Date::now() as i64).unwrap_or_default()
    }

    async fn load_waiting(&self, user_id: Uuid) -> Result<Vec<RecordWrite>, DeviceError> {
        let writes = self.0.load_waiting(&user_id.to_string()).await;
        Ok(read(&writes.map_err(fail)?)?.unwrap_or_default())
    }

    async fn save_waiting(
        &self,
        user_id: Uuid,
        writes: &[RecordWrite],
        settled: &[Uuid],
    ) -> Result<(), DeviceError> {
        let settled = settled.iter().map(Uuid::to_string).collect();
        self.0
            .save_waiting(&user_id.to_string(), &to_text(&writes)?, settled)
            .await
            .map_err(fail)
    }

    async fn load_file(
        &self,
        user_id: Uuid,
        id: Uuid,
    ) -> Result<Option<(String, Vec<u8>)>, DeviceError> {
        let (user_id, id) = (user_id.to_string(), id.to_string());
        let file = self.0.load_file(&user_id, &id).await.map_err(fail)?;
        if file.is_undefined() {
            return Ok(None);
        }
        let file: HostFile = file.unchecked_into();
        Ok(Some((file.kid(), file.content())))
    }

    async fn save_file(
        &self,
        user_id: Uuid,
        id: Uuid,
        kid: &str,
        content: &[u8],
    ) -> Result<(), DeviceError> {
        self.0
            .save_file(&user_id.to_string(), &id.to_string(), kid, content.to_vec())
            .await
            .map_err(fail)
    }

    async fn remove_files(&self, user_id: Uuid, ids: &[Uuid]) -> Result<(), DeviceError> {
        let ids = ids.iter().map(Uuid::to_string).collect();
        let removed = self.0.remove_files(&user_id.to_string(), ids).await;
        removed.map_err(fail)
    }

    async fn forget(&self, user_id: Uuid) -> Result<(), DeviceError> {
        self.0.forget(&user_id.to_string()).await.map_err(fail)
    }

    async fn shrink(&self, mime: &str, photo: &[u8]) -> Option<Vec<u8>> {
        let small = self.0.shrink(mime, photo.to_vec()).await.ok()?;
        let small = small.dyn_ref::<js_sys::Uint8Array>()?;
        Some(small.to_vec())
    }
}
