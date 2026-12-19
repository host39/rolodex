//! One Linux WebKit window for the independently started Rolodex client.

use std::{
    io,
    net::{Ipv4Addr, SocketAddr, TcpStream},
    time::Duration,
};

use tauri::{Url, WebviewUrl, WebviewWindowBuilder, webview::NewWindowResponse};

const PORT: u16 = 8765;

fn permitted(url: &Url) -> bool {
    url.scheme() == "http"
        && url.host_str() == Some("127.0.0.1")
        && url.port() == Some(PORT)
        && url.username().is_empty()
        && url.password().is_none()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let endpoint = SocketAddr::from((Ipv4Addr::LOCALHOST, PORT));
    TcpStream::connect_timeout(&endpoint, Duration::from_secs(2)).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("Start rolodex-web at http://{endpoint} before opening Rolodex"),
        )
    })?;
    let url = Url::parse(&format!("http://{endpoint}/"))?;

    tauri::Builder::default()
        // Do not give the page Tauri's native invocation key or transport script.
        .invoke_system("")
        .setup(move |app| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .title("Rolodex")
                .inner_size(1200.0, 800.0)
                .min_inner_size(360.0, 480.0)
                .incognito(true)
                .devtools(false)
                .disable_drag_drop_handler()
                .on_navigation(permitted)
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permits_local_app_navigation() {
        for target in [
            "http://127.0.0.1:8765/",
            "http://127.0.0.1:8765/contacts?q=test#detail",
        ] {
            assert!(permitted(&Url::parse(target).unwrap()));
        }
    }

    #[test]
    fn rejects_other_destinations() {
        for target in [
            "http://127.0.0.1:8766/",
            "http://localhost:8765/",
            "http://127.0.0.1:8765@example.org/",
            "http://user@127.0.0.1:8765/",
            "http://127.0.0.1.example.org:8765/",
            "https://127.0.0.1:8765/",
            "https://example.org/",
            "file:///tmp/page.html",
            "data:text/plain,test",
            "blob:http://127.0.0.1:8765/test",
            "tauri://localhost/",
            "mailto:test@example.org",
        ] {
            assert!(!permitted(&Url::parse(target).unwrap()), "{target}");
        }
    }
}
