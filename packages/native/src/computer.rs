//! The secret store, files and links on a computer. On Android, `ShellPlugin.kt` does the same.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use keyring_core::api::CredentialStoreApi;
use keyring_core::{Entry, Error};
use serde::Serialize;
use tauri::{AppHandle, Url, Wry};
use tauri_plugin_dialog::DialogExt;
use tokio::sync::oneshot;
use zbus_secret_service_keyring_store::Store;

const SERVICE: &str = "com.host39.rolodex";
const NAME: &str = "account";
const NOT_SAVED: &str = "Rolodex Could Not Save the File There";

#[derive(Serialize)]
pub struct Kept {
    kept: bool,
}

#[derive(Default, Serialize)]
pub struct Recalled {
    #[serde(skip_serializing_if = "Option::is_none")]
    secret: Option<String>,
    /// The secret may still be there, but the store did not open.
    refused: bool,
}

/// Runs a step on a thread of its own. The person may take a while to open the store, and its
/// connection must not be dropped on a thread of the async runtime.
async fn ask<T: Send + 'static>(
    step: impl FnOnce(&Entry) -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    let (send, receive) = oneshot::channel();
    std::thread::spawn(move || {
        let answer = Store::new()
            .and_then(|store| store.build(SERVICE, NAME, None))
            .and_then(|entry| step(&entry));
        // Nobody listens once the app closes.
        let _ = send.send(answer);
    });
    receive.await.unwrap_or(Err(Error::NoEntry))
}

#[tauri::command]
pub async fn keep(secret: String) -> Kept {
    let kept = ask(move |entry| entry.set_password(&secret)).await;
    Kept { kept: kept.is_ok() }
}

#[tauri::command]
pub async fn recall() -> Recalled {
    match ask(Entry::get_password).await {
        Ok(secret) => Recalled {
            secret: Some(secret),
            refused: false,
        },
        Err(Error::NoEntry) => Recalled::default(),
        Err(_) => Recalled {
            secret: None,
            refused: true,
        },
    }
}

#[tauri::command]
pub async fn forget() -> Result<(), &'static str> {
    match ask(Entry::delete_credential).await {
        Err(error) if may_remain(&error) => {
            Err("The Password Store of This Computer Is Locked and Still Has Your Key")
        }
        _ => Ok(()),
    }
}

/// Whether the secret can still be there after deleting it failed. A store that is locked has it,
/// and a computer without a store never kept it.
fn may_remain(error: &Error) -> bool {
    !matches!(error, Error::NoEntry | Error::PlatformFailure(_))
}

#[tauri::command]
pub async fn save(app: AppHandle<Wry>, name: String, content: String) -> Result<(), &'static str> {
    let content = STANDARD.decode(content).map_err(|_| NOT_SAVED)?;
    let (send, receive) = oneshot::channel();
    app.dialog().file().set_file_name(name).save_file(|place| {
        let _ = send.send(place);
    });
    let Some(place) = receive.await.ok().flatten() else {
        return Ok(());
    };
    let path = place.into_path().map_err(|_| NOT_SAVED)?;
    let written = tauri::async_runtime::spawn_blocking(move || std::fs::write(path, content));
    written.await.map_err(|_| NOT_SAVED)?.map_err(|_| NOT_SAVED)
}

/// Whether another app may get the link.
fn can_visit(address: &str) -> bool {
    Url::parse(address).is_ok_and(|address| {
        matches!(
            address.scheme(),
            "https" | "http" | "tel" | "sms" | "mailto"
        )
    })
}

#[tauri::command]
pub fn visit(address: &str) {
    if can_visit(address) {
        // No app on this computer opens the link.
        let _ = tauri_plugin_opener::open_url(address, None::<&str>);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_open_no_programs() {
        for address in [
            "https://example.com",
            "tel:+12025550101",
            "mailto:a@example.com",
        ] {
            assert!(can_visit(address), "{address}");
        }
        for address in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "ssh://example.com",
            "/bin/sh",
        ] {
            assert!(!can_visit(address), "{address}");
        }
    }

    #[test]
    fn a_locked_store_still_has_the_secret() {
        assert!(may_remain(&Error::NoStorageAccess("locked".into())));
        assert!(!may_remain(&Error::PlatformFailure("no store".into())));
        assert!(!may_remain(&Error::NoEntry));
    }

    /// Needs an open password store on the session bus (`apps/dca/README.md`).
    #[tokio::test]
    #[ignore = "needs a password store"]
    async fn the_store_keeps_one_secret() {
        assert!(keep("first".to_owned()).await.kept);
        assert!(keep("second".to_owned()).await.kept);
        assert_eq!(recall().await.secret.as_deref(), Some("second"));
        forget().await.unwrap();
        forget().await.unwrap();
        let recalled = recall().await;
        assert!(recalled.secret.is_none() && !recalled.refused);
    }
}
