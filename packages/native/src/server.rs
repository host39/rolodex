//! Requests to the server that the person typed in. The page cannot make them itself, because its
//! policy allows no other origin.

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use reqwest::{Certificate, Client, Method, Response, Url, redirect};
use tauri::State;
use tauri::ipc;
use tokio::sync::OnceCell;

const KEY_HEADER: &str = "x-key-id";
const NO_ADDRESS: &str = "Enter the Address of Your Server, Such as https://rolodex.example.com";
const NO_ANSWER: &str = "The Server Does Not Answer";
#[cfg(target_os = "android")]
const NAME: &str = "Rolodex App (Android)";
#[cfg(not(target_os = "android"))]
const NAME: &str = "Rolodex App (Linux)";

#[cfg_attr(not(target_os = "android"), derive(Default))]
pub struct Server {
    client: OnceCell<Client>,
    #[cfg(target_os = "android")]
    phone: tauri::plugin::PluginHandle<tauri::Wry>,
}

impl Server {
    #[cfg(target_os = "android")]
    pub fn new(phone: tauri::plugin::PluginHandle<tauri::Wry>) -> Self {
        Self {
            client: OnceCell::new(),
            phone,
        }
    }

    /// The authorities that the phone trusts, those that its owner added included.
    #[cfg(target_os = "android")]
    async fn authorities(&self) -> Option<Vec<Certificate>> {
        #[derive(serde::Deserialize)]
        struct Trusted {
            certificates: Vec<String>,
        }
        let trusted: Trusted = self
            .phone
            .run_mobile_plugin_async("trusted", ())
            .await
            .ok()?;
        let read = |text: String| Certificate::from_der(&STANDARD.decode(text).ok()?).ok();
        Some(trusted.certificates.into_iter().filter_map(read).collect())
    }

    /// Elsewhere the system checks certificates.
    #[cfg(not(target_os = "android"))]
    async fn authorities(&self) -> Option<Vec<Certificate>> {
        None
    }

    async fn client(&self) -> reqwest::Result<&Client> {
        let make = || async { connect(self.authorities().await) };
        self.client.get_or_try_init(make).await
    }
}

fn connect(authorities: Option<Vec<Certificate>>) -> reqwest::Result<Client> {
    // Fails when it is set already.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let client = Client::builder()
        .user_agent(NAME)
        .redirect(redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(60));
    match authorities {
        Some(authorities) => client.tls_certs_only(authorities),
        None => client,
    }
    .build()
}

/// Only the API of a server that is reached with TLS, or that runs on this machine.
fn to_url(server: &str, path: &str) -> Option<Url> {
    let server = Url::parse(server).ok()?;
    let is_here = matches!(server.host_str(), Some("localhost" | "127.0.0.1"));
    let url = server.join(path).ok()?;
    let is_allowed = (server.scheme() == "https" || (server.scheme() == "http" && is_here))
        && server.username().is_empty()
        && server.password().is_none()
        && url.origin() == server.origin()
        && url.path().starts_with("/api/");
    is_allowed.then_some(url)
}

/// The status in two bytes, the length of the key id in one, the key id, and the content.
async fn pack(response: Response) -> reqwest::Result<Vec<u8>> {
    let kid = response.headers().get(KEY_HEADER);
    let kid = kid
        .and_then(|kid| kid.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let mut packed = response.status().as_u16().to_be_bytes().to_vec();
    match u8::try_from(kid.len()) {
        Ok(length) => {
            packed.push(length);
            packed.extend(kid.as_bytes());
        }
        Err(_) => packed.push(0),
    }
    packed.extend(response.bytes().await?);
    Ok(packed)
}

/// `body` is base64, because Android hands only text to an app.
#[tauri::command]
pub async fn send(
    state: State<'_, Server>,
    server: String,
    method: String,
    path: String,
    token: Option<String>,
    kid: Option<String>,
    body: String,
) -> Result<ipc::Response, &'static str> {
    let url = to_url(&server, &path).ok_or(NO_ADDRESS)?;
    let method = Method::from_bytes(method.as_bytes()).map_err(|_| NO_ANSWER)?;
    let body = STANDARD.decode(body).map_err(|_| NO_ANSWER)?;
    let client = state.client().await.map_err(|_| NO_ANSWER)?;
    let mut request = client.request(method, url);
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    if let Some(kid) = kid {
        request = request.header(KEY_HEADER, kid);
    } else if !body.is_empty() {
        request = request.header("content-type", "application/json");
    }
    if !body.is_empty() {
        request = request.body(body);
    }
    let response = request.send().await.map_err(|_| NO_ANSWER)?;
    if response.status().is_redirection() {
        return Err(NO_ANSWER);
    }
    let packed = pack(response).await.map_err(|_| NO_ANSWER)?;
    Ok(ipc::Response::new(packed))
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    #[test]
    fn only_the_api_of_a_protected_server_is_reached() {
        let allowed = [
            ("https://rolodex.example.com", "/api/v1/records?cursor=3"),
            ("https://rolodex.example.com:8443/", "/api/auth/session"),
            ("http://127.0.0.1:3000", "/api/v1/records"),
        ];
        for (server, path) in allowed {
            assert!(to_url(server, path).is_some(), "{server}{path}");
        }
        let refused = [
            ("http://rolodex.example.com", "/api/v1/records"),
            ("http://localhost.example.com", "/api/v1/records"),
            ("https://user:pass@rolodex.example.com", "/api/v1/records"),
            (
                "https://rolodex.example.com",
                "//other.example/api/v1/records",
            ),
            ("https://rolodex.example.com", "https://other.example/api/"),
            ("https://rolodex.example.com", "/api/../ready"),
            ("file:///etc/passwd", "/api/"),
            ("rolodex.example.com", "/api/v1/records"),
        ];
        for (server, path) in refused {
            assert!(to_url(server, path).is_none(), "{server}{path}");
        }
    }

    #[tokio::test]
    async fn an_answer_keeps_its_status_key_and_content() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0; 1024];
            let length = socket.read(&mut request).await.unwrap();
            let answer =
                b"HTTP/1.1 409 Conflict\r\nx-key-id: abc\r\ncontent-length: 2\r\n\r\n\x00\xff";
            socket.write_all(answer).await.unwrap();
            String::from_utf8_lossy(&request[..length]).into_owned()
        });
        let url = to_url(&address, "/api/v1/files/1").unwrap();
        let response = connect(None).unwrap().get(url).send().await.unwrap();
        assert_eq!(pack(response).await.unwrap(), b"\x01\x99\x03abc\x00\xff");
        assert!(server.await.unwrap().contains(NAME));
    }
}
